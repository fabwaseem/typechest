// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
pub mod commands;
pub mod core;
pub mod db;
pub mod error;
pub mod platform;
pub mod service;
pub mod worker;

use service::library::Library;
use service::watch::Watch;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::http::{Response, StatusCode, header};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
use tauri_plugin_window_state::StateFlags;

const FOLDER: &str = "TYPECHEST_DATA_DIR";

fn custom_dir() -> Option<PathBuf> {
    std::env::var_os(FOLDER)
        .filter(|d| !d.is_empty())
        .and_then(|d| std::path::absolute(d).ok())
}

/// The window's place is kept beside the other data. The plugin joins this to the usual
/// folder, and an absolute path replaces it.
fn window_file() -> String {
    custom_dir().map_or_else(
        || ".window-state.json".into(),
        |d| d.join("window-state.json").to_string_lossy().into_owned(),
    )
}

#[derive(Default)]
struct Watching(Mutex<Option<Watch>>);

/// Watches the folders that are in the library now.
pub fn rewatch(app: &AppHandle) {
    let (Some(lib), Some(w)) = (app.try_state::<Arc<Library>>(), app.try_state::<Watching>()) else {
        return;
    };
    let want: HashSet<PathBuf> = lib
        .db
        .folders()
        .unwrap_or_default()
        .into_iter()
        .filter(|f| f.origin == core::filter::Origin::Folder)
        .map(|f| f.path.into())
        .filter(|p: &PathBuf| p.is_dir())
        .collect();
    if let Ok(mut w) = w.0.lock() {
        if w.is_none() {
            let app = app.clone();
            *w = Watch::new(move |paths| {
                let Some(lib) = app.try_state::<Arc<Library>>() else { return };
                let ids: HashSet<i64> = lib
                    .db
                    .folders()
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|f| paths.iter().any(|p| p.starts_with(&f.path)))
                    .map(|f| f.id)
                    .collect();
                if !ids.is_empty() {
                    let _ = app.emit("folders-changed", ids);
                }
            })
            .inspect_err(|e| tracing::warn!("folders are not watched: {e}"))
            .ok();
        }
        if let Some(w) = w.as_mut() {
            w.set(want);
        }
    }
}

/// `face://localhost/<id>` serves one font file to the page's own font loader, which checks
/// it again in the browser's sandbox.
fn serve_font(lib: &Library, path: &str) -> Response<Vec<u8>> {
    let made = path
        .trim_start_matches('/')
        .parse::<i64>()
        .ok()
        .and_then(|id| lib.entry(id).ok())
        .and_then(|e| {
            if e.format == core::sfnt::Format::Ttc {
                let r = worker::Request::Standalone { path: e.path.clone().into(), index: e.meta.index };
                lib.pool.call(&r, service::library::PATIENCE).ok().map(|r| r.1)
            } else {
                std::fs::read(&e.path).ok()
            }
        });
    let (status, body) = match made {
        Some(b) => (StatusCode::OK, b),
        None => (StatusCode::NOT_FOUND, Vec::new()),
    };
    let origin = if cfg!(debug_assertions) { "http://localhost:1446" } else if cfg!(windows) { "http://tauri.localhost" } else { "tauri://localhost" };
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "font/sfnt")
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin)
        .header(header::CACHE_CONTROL, "no-store")
        .body(body)
        .unwrap_or_default()
}

fn open_library(dir: PathBuf) -> error::Result<Library> {
    let program = std::env::current_exe()?;
    Library::open(dir, program, Arc::new(platform::fonts::System))
}

pub fn run() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::WARN)
        .with_writer(std::io::stderr)
        .init();
    let built = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_filename(window_file())
                .with_state_flags(StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED)
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::Builder::new().open_js_links_on_click(false).build())
        .register_asynchronous_uri_scheme_protocol("face", |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            tauri::async_runtime::spawn_blocking(move || {
                let Some(lib) = app.try_state::<Arc<Library>>() else { return };
                responder.respond(serve_font(&lib, request.uri().path()));
            });
        })
        .setup(|app| {
            let dir = match custom_dir() {
                Some(d) => d,
                None => app.path().app_data_dir()?,
            };
            match open_library(dir.clone()) {
                Ok(lib) => {
                    app.manage(Arc::new(lib));
                    app.manage(Watching::default());
                }
                Err(e) => {
                    // The window is useless without its data, so say why and stop.
                    app.dialog()
                        .message(format!("{}\n\nFolder: {}\n{}", e.message, dir.display(), e.detail.unwrap_or_default()))
                        .title("Typechest cannot start")
                        .kind(MessageDialogKind::Error)
                        .blocking_show();
                    std::process::exit(1);
                }
            }
            #[cfg(windows)]
            if let Some(w) = app.get_webview_window("main") {
                platform::chrome::attach(&w);
            }
            let handle = app.handle().clone();
            std::thread::spawn(move || rewatch(&handle));
            Ok(())
        })
        .invoke_handler(commands::handler())
        .build(tauri::generate_context!());
    match built {
        Ok(app) => app.run(|app, event| {
            if let tauri::RunEvent::Exit = event
                && let Some(lib) = app.try_state::<Arc<Library>>()
            {
                lib.pool.close();
            }
        }),
        Err(e) => {
            tracing::error!("Typechest stopped: {e}");
            std::process::exit(1);
        }
    }
}

/// `typechest --deactivate-all`: gives the system back exactly as it was. No window opens.
pub fn deactivate_all() -> i32 {
    let dir = custom_dir().or_else(|| Some(platform::data_home()?.join("com.typechest.desktop")));
    let Some(dir) = dir.filter(|d| d.join("library.db").is_file()) else {
        return 0;
    };
    let done = db::Db::open(&dir.join("library.db")).and_then(|db| {
        let a = service::activation::Activator::new(Arc::new(db), Arc::new(platform::fonts::System), dir.join("active"));
        let left = a.all_off()?;
        // Clears copies that another program was still holding earlier.
        let _ = a.tidy();
        Ok(left)
    });
    i32::from(!matches!(done, Ok(0)))
}
