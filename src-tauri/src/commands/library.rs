// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
use super::{Lib, work};
use crate::core::filter::{Facets, Filter, Origin};
use crate::core::meta::{GlyphPage, Sheet};
use crate::error::{AppError, Result};
use crate::platform::NAME;
use crate::service::checkup::{Checkup, Moved};
use crate::service::library::{FaceRow, Found, Library, Overview, PATIENCE, Switched, unreadable};
use crate::service::scan::{Progress, Summary};
use crate::worker::Request;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};

#[tauri::command]
pub async fn overview(lib: Lib<'_>) -> Result<Overview> {
    work(&lib, Library::overview).await
}

#[tauri::command]
pub async fn find(lib: Lib<'_>, filter: Filter, sort: String) -> Result<Found> {
    work(&lib, move |l| Ok(l.find(&filter, &sort))).await
}

#[tauri::command]
pub async fn facets(lib: Lib<'_>, scope: String) -> Result<Facets> {
    work(&lib, move |l| Ok(l.facets(&scope))).await
}

#[tauri::command]
pub async fn family(lib: Lib<'_>, key: String) -> Result<Vec<FaceRow>> {
    work(&lib, move |l| Ok(l.family(&key))).await
}

#[tauri::command]
pub async fn rows(lib: Lib<'_>, ids: Vec<i64>) -> Result<Vec<FaceRow>> {
    work(&lib, move |l| Ok(l.rows(&ids))).await
}

#[tauri::command]
pub fn languages() -> Vec<&'static str> {
    Library::language_names()
}

#[tauri::command]
pub async fn add_folder(lib: Lib<'_>, app: AppHandle, path: String) -> Result<i64> {
    let id = work(&lib, move |l| {
        let p = std::path::absolute(&path)?;
        if !p.is_dir() {
            return Err(AppError::input("That folder does not exist.").hint("Choose another folder."));
        }
        if p.starts_with(&l.dir) {
            return Err(AppError::input("That is Typechest's own data folder.").hint("Choose the folder where you keep your fonts."));
        }
        // The system's own fonts have their own place in the sidebar, where they cannot be changed.
        if l.system.folders().iter().any(|f| p.starts_with(f)) {
            return Err(AppError::input(format!("The fonts in that folder are already listed under {NAME} fonts.")));
        }
        if let Some(f) = l
            .db
            .folders()?
            .iter()
            .find(|f| f.origin == Origin::Folder && p.starts_with(&f.path) && p != Path::new(&f.path))
        {
            return Err(AppError::input(format!("This folder is inside {}, which is already in the library.", f.path)));
        }
        l.db.add_folder(&p.to_string_lossy(), Origin::Folder)
    })
    .await?;
    crate::rewatch(&app);
    Ok(id)
}

#[tauri::command]
pub async fn add_sample(lib: Lib<'_>, app: AppHandle) -> Result<i64> {
    let dir = app
        .path()
        .resource_dir()
        .map(|d| d.join("resources/sample"))
        .map_err(|e| AppError::internal("The sample fonts could not be found.").detail(e))?;
    // Development builds keep resources in the source folder.
    let dir = if dir.is_dir() { dir } else { Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/sample") };
    work(&lib, move |l| {
        if !dir.is_dir() {
            return Err(AppError::input("The sample fonts are missing.").hint("Install Typechest again to restore them."));
        }
        // Windows' long-path prefix would show in the interface.
        let p = dir.to_string_lossy().trim_start_matches(r"\\?\").to_string();
        l.db.add_folder(&p, Origin::Sample)
    })
    .await
}

#[tauri::command]
pub async fn remove_folder(lib: Lib<'_>, app: AppHandle, id: i64) -> Result<()> {
    work(&lib, move |l| {
        // Fonts that are on must not lose the switch that turns them off.
        let on: Vec<i64> = {
            let c = l.read();
            let kept: std::collections::HashSet<&str> =
                c.entries.values().filter(|e| e.folder != id).map(|e| e.hash.as_str()).collect();
            c.entries
                .values()
                .filter(|e| e.folder == id && c.marks.active.contains(&e.id) && !kept.contains(e.hash.as_str()))
                .map(|e| e.id)
                .collect()
        };
        let off = l.deactivate(&on)?;
        if let Some(t) = off.refused.first() {
            return Err(AppError::input(format!("{} could not be turned off, so the folder stays.", t.label)).hint(t.reason.clone()));
        }
        l.db.with().execute("DELETE FROM folders WHERE id=? AND origin<>'windows'", [id])?;
        l.reload()
    })
    .await?;
    crate::rewatch(&app);
    Ok(())
}

/// Scans one folder, or `null` for the fonts Windows has.
#[tauri::command]
pub async fn scan(lib: Lib<'_>, folder: Option<i64>, progress: Channel<Progress>) -> Result<Summary> {
    work(&lib, move |l| {
        let folder = match folder {
            Some(id) => id,
            None => l.db.add_folder("Fonts in Windows", Origin::Windows)?,
        };
        let folder = l
            .db
            .folders()?
            .into_iter()
            .find(|f| f.id == folder)
            .ok_or_else(|| AppError::input("That folder is no longer in the library."))?;
        l.scan(&folder, &|p| {
            let _ = progress.send(p);
        })
    })
    .await
}

#[tauri::command]
pub fn stop_scan(lib: Lib<'_>) {
    lib.stop.store(true, Ordering::Relaxed);
}

#[tauri::command]
pub async fn sheet(lib: Lib<'_>, id: i64) -> Result<Sheet> {
    work(&lib, move |l| l.sheet(id)).await
}

#[tauri::command]
pub async fn glyphs(
    lib: Lib<'_>,
    id: i64,
    axes: Vec<(String, f32)>,
    start: u32,
    count: u32,
    find: String,
) -> Result<GlyphPage> {
    work(&lib, move |l| {
        let e = l.entry(id)?;
        l.pool
            .typed(&Request::Glyphs { path: PathBuf::from(&e.path), index: e.meta.index, axes, start, count, find }, PATIENCE)
            .map_err(|f| unreadable(&f))
    })
    .await
}

#[tauri::command]
pub async fn activate(lib: Lib<'_>, ids: Vec<i64>, force: bool) -> Result<Switched> {
    work(&lib, move |l| l.activate(&ids, force)).await
}

#[tauri::command]
pub async fn deactivate(lib: Lib<'_>, ids: Vec<i64>) -> Result<Switched> {
    work(&lib, move |l| l.deactivate(&ids)).await
}

/// Also reaches fonts whose files have left the library.
#[tauri::command]
pub async fn deactivate_all(lib: Lib<'_>) -> Result<usize> {
    work(&lib, |l| {
        let left = l.activator.all_off()?;
        l.remark()?;
        Ok(left)
    })
    .await
}

#[tauri::command]
pub async fn checkup(lib: Lib<'_>) -> Result<Checkup> {
    work(&lib, Library::checkup).await
}

#[tauri::command]
pub async fn set_aside(lib: Lib<'_>, app: AppHandle, files: Vec<i64>) -> Result<Option<Moved>> {
    let Some(dir) = super::system::ask_folder(&app, "Move the extra copies to").await? else {
        return Ok(None);
    };
    work(&lib, move |l| l.set_aside(&files, &dir)).await.map(Some)
}

#[tauri::command]
pub async fn move_back(lib: Lib<'_>, ids: Vec<i64>) -> Result<Vec<String>> {
    work(&lib, move |l| l.move_back(&ids)).await
}

#[tauri::command]
pub async fn save_repaired(lib: Lib<'_>, app: AppHandle, id: i64) -> Result<Option<String>> {
    let e = lib.entry(id)?;
    let ext = if e.format == crate::core::sfnt::Format::Otf { "otf" } else { "ttf" };
    let stem = Path::new(&e.path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let Some(to) = super::system::ask_save(&app, "Save a corrected copy", &format!("{stem} corrected.{ext}"), "Font", ext).await? else {
        return Ok(None);
    };
    let shown = to.to_string_lossy().into_owned();
    work(&lib, move |l| l.save_repaired(id, &to)).await?;
    Ok(Some(shown))
}

#[derive(Serialize)]
pub struct Started {
    ended: Vec<String>,
    repaired: usize,
}

/// What start-up had to put right.
#[tauri::command]
pub fn started(lib: Lib<'_>) -> Started {
    Started { ended: lib.started.ended.clone(), repaired: lib.started.repaired }
}
