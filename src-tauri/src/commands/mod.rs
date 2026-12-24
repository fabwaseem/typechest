// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Thin commands. Everything that reads files or waits runs off the main thread.
mod jobs;
mod library;
mod marks;
mod output;
mod system;

use crate::error::{AppError, Result};
use crate::service::library::Library;
use std::sync::Arc;
use tauri::State;
use tauri::ipc::Invoke;

pub type Lib<'a> = State<'a, Arc<Library>>;

pub async fn work<T: Send + 'static>(
    lib: &Lib<'_>,
    f: impl FnOnce(&Library) -> Result<T> + Send + 'static,
) -> Result<T> {
    let lib = Arc::clone(lib.inner());
    tauri::async_runtime::spawn_blocking(move || f(&lib))
        .await
        .map_err(|e| AppError::internal("That did not finish.").detail(e))?
}

pub fn handler() -> impl Fn(Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        library::overview,
        library::find,
        library::facets,
        library::family,
        library::rows,
        library::languages,
        library::add_folder,
        library::add_sample,
        library::remove_folder,
        library::scan,
        library::stop_scan,
        library::sheet,
        library::glyphs,
        library::activate,
        library::deactivate,
        library::deactivate_all,
        library::checkup,
        library::set_aside,
        library::move_back,
        library::save_repaired,
        library::started,
        jobs::jobs,
        jobs::new_job,
        jobs::sample_job,
        jobs::job,
        jobs::job_detail,
        jobs::job_files,
        jobs::job_drop_files,
        jobs::job_halt,
        jobs::job_match,
        jobs::job_swap,
        jobs::job_fill,
        jobs::job_ready,
        jobs::job_away,
        jobs::job_edit,
        jobs::delete_job,
        jobs::restore_job,
        jobs::job_handover,
        jobs::open_handover,
        jobs::owned_licence,
        jobs::set_licence,
        jobs::pick_proof,
        marks::star,
        marks::tag,
        marks::rename_tag,
        marks::set_class,
        marks::save_collection,
        marks::delete_collection,
        marks::save_project,
        marks::delete_project,
        marks::restore_project,
        marks::project_add,
        marks::project_remove,
        marks::project_members,
        marks::pairings,
        marks::save_pairing,
        marks::delete_pairing,
        output::specimen_preview,
        output::specimen_save,
        output::css,
        output::css_save,
        system::settings,
        system::set_setting,
        system::about,
        system::export_data,
        system::import_data,
        system::pick_folder,
        system::pick_documents,
        system::reveal,
        system::open_file,
        system::open_link,
        system::open_notices,
        system::window_theme,
        system::set_title,
    ]
}
