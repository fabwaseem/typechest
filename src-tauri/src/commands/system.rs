// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
use super::{Lib, work};
use crate::error::{AppError, Result};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

/// Tests cannot click a system dialog, so debug builds read the answer from a file.
#[cfg(debug_assertions)]
fn test_answer() -> Option<Vec<PathBuf>> {
    let file = std::env::var_os("TYPECHEST_TEST_PICK")?;
    let text = std::fs::read_to_string(file).unwrap_or_default();
    Some(text.lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect())
}
#[cfg(not(debug_assertions))]
fn test_answer() -> Option<Vec<PathBuf>> {
    None
}

pub fn parent(p: &Path) -> PathBuf {
    p.parent().map(Path::to_path_buf).unwrap_or_default()
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| AppError::internal("The dialog did not open.").detail(e))
}

pub async fn ask_folder(app: &AppHandle, title: &str) -> Result<Option<PathBuf>> {
    if let Some(a) = test_answer() {
        return Ok(a.into_iter().next());
    }
    let mut d = app.dialog().file().set_title(title);
    if let Some(w) = app.get_webview_window("main") {
        d = d.set_parent(&w);
    }
    Ok(blocking(move || d.blocking_pick_folder()).await?.and_then(|p| p.into_path().ok()))
}

pub async fn ask_save(app: &AppHandle, title: &str, name: &str, kind: &str, ext: &str) -> Result<Option<PathBuf>> {
    if let Some(a) = test_answer() {
        return Ok(a.into_iter().next());
    }
    let mut d = app.dialog().file().set_title(title).set_file_name(name).add_filter(kind, &[ext]);
    if let Some(w) = app.get_webview_window("main") {
        d = d.set_parent(&w);
    }
    Ok(blocking(move || d.blocking_save_file()).await?.and_then(|p| p.into_path().ok()))
}

pub async fn ask_files(app: &AppHandle, title: &str, kind: &str, ext: &[&str]) -> Result<Vec<PathBuf>> {
    if let Some(a) = test_answer() {
        return Ok(a);
    }
    let mut d = app.dialog().file().set_title(title).add_filter(kind, ext);
    if let Some(w) = app.get_webview_window("main") {
        d = d.set_parent(&w);
    }
    Ok(blocking(move || d.blocking_pick_files())
        .await?
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| p.into_path().ok())
        .collect())
}

fn strings(v: Vec<PathBuf>) -> Vec<String> {
    v.into_iter().map(|p| p.to_string_lossy().into_owned()).collect()
}

#[tauri::command]
pub async fn pick_folder(app: AppHandle) -> Result<Option<String>> {
    Ok(ask_folder(&app, "Choose a folder of fonts").await?.map(|p| p.to_string_lossy().into_owned()))
}

#[tauri::command]
pub async fn pick_documents(app: AppHandle) -> Result<Vec<String>> {
    Ok(strings(ask_files(&app, "Choose the client's files", "Client files", &["indd", "idml", "ai", "psd", "psb", "pdf", "docx", "pptx", "svg"]).await?))
}

const SETTINGS: &[&str] = &["theme", "keepActive", "view", "welcomed", "pairing"];

#[tauri::command]
pub async fn settings(lib: Lib<'_>) -> Result<BTreeMap<String, String>> {
    work(&lib, |l| {
        Ok(l.db
            .pairs("SELECT key, value FROM settings")?
            .into_iter()
            .filter(|(k, _)| SETTINGS.contains(&k.as_str()))
            .collect())
    })
    .await
}

#[tauri::command]
pub async fn set_setting(lib: Lib<'_>, key: String, value: Option<String>) -> Result<()> {
    work(&lib, move |l| {
        if !SETTINGS.contains(&key.as_str()) || value.as_ref().is_some_and(|v| v.len() > 200_000) {
            return Err(AppError::input("That setting is not known."));
        }
        l.db.set(&key, value.as_deref())
    })
    .await
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Notices {
    Licence,
    Others,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct About {
    version: String,
    data_folder: String,
    active_folder: String,
}

#[tauri::command]
pub fn about(lib: Lib<'_>, app: AppHandle) -> About {
    About {
        version: app.package_info().version.to_string(),
        data_folder: lib.dir.to_string_lossy().into_owned(),
        active_folder: lib.activator.dir().to_string_lossy().into_owned(),
    }
}

#[tauri::command]
pub async fn export_data(lib: Lib<'_>, app: AppHandle) -> Result<Option<String>> {
    let Some(to) = ask_save(&app, "Export your Typechest data", "Typechest data.json", "JSON", "json").await? else {
        return Ok(None);
    };
    work(&lib, move |l| {
        std::fs::write(&to, serde_json::to_vec_pretty(&l.export_data()?)?)?;
        Ok(Some(to.to_string_lossy().into_owned()))
    })
    .await
}

#[tauri::command]
pub async fn import_data(lib: Lib<'_>, app: AppHandle) -> Result<Option<usize>> {
    let Some(from) = ask_files(&app, "Import Typechest data", "JSON", &["json"]).await?.into_iter().next() else {
        return Ok(None);
    };
    let n = work(&lib, move |l| l.import_data(&std::fs::read_to_string(&from)?)).await?;
    crate::rewatch(&app);
    Ok(Some(n))
}

/// Shows a font, or a folder Typechest uses, in the system's file manager.
#[tauri::command]
pub async fn reveal(app: AppHandle, path: String) -> Result<()> {
    let p = PathBuf::from(&path);
    if !p.is_absolute() || !p.exists() {
        return Err(AppError::input("That file is no longer there.").hint("Scan the folder again to refresh the library."));
    }
    let done = if p.is_dir() {
        app.opener().open_path(path, None::<&str>)
    } else {
        app.opener().reveal_item_in_dir(p)
    };
    done.map_err(|e| AppError::internal("The folder could not be shown.").detail(e))
}

/// Opens an exported PDF or PNG in the user's usual program, for example to print it.
#[tauri::command]
pub async fn open_file(app: AppHandle, path: String) -> Result<()> {
    let p = Path::new(&path);
    let safe = p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["pdf", "png"].contains(&e.to_lowercase().as_str()));
    if !p.is_absolute() || !safe || !p.is_file() {
        return Err(AppError::input("That file cannot be opened from here."));
    }
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|e| AppError::internal("The file could not be opened.").detail(e))
}

/// The app's own licence, or those of the components inside it, as a text file beside it.
#[tauri::command]
pub async fn open_notices(app: AppHandle, which: Notices) -> Result<()> {
    let name = match which {
        Notices::Licence => "resources/LICENSE.txt",
        Notices::Others => "resources/notices.txt",
    };
    let file = app.path().resolve(name, tauri::path::BaseDirectory::Resource)
        .map_err(|e| AppError::internal("That text is missing. Install Typechest again to bring it back.").detail(e))?;
    app.opener()
        .open_path(file.to_string_lossy(), None::<&str>)
        .map_err(|e| AppError::internal("The text could not be opened.").detail(e))
}

/// Web addresses only. Fonts supply some of these, so nothing else is allowed.
#[tauri::command]
pub async fn open_link(app: AppHandle, url: String) -> Result<()> {
    let ok = (url.starts_with("https://") || url.starts_with("http://"))
        && url.len() < 2000
        && !url.contains(|c: char| c.is_control() || c.is_whitespace() || "\"<>".contains(c));
    if !ok {
        return Err(AppError::input("That is not a web address."));
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| AppError::internal("Your browser did not open.").detail(e))
}

#[tauri::command]
pub fn window_theme(window: WebviewWindow, theme: String) -> Result<()> {
    let t = match theme.as_str() {
        "light" => Some(tauri::Theme::Light),
        "dark" => Some(tauri::Theme::Dark),
        _ => None,
    };
    window.set_theme(t).map_err(|e| AppError::internal("The theme could not be changed.").detail(e))
}

#[tauri::command]
pub fn set_title(window: WebviewWindow, title: String) {
    let _ = window.set_title(&title);
}
