// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
use super::{Lib, work};
use crate::core::rights::{Owned, Use};
use crate::error::{AppError, Result};
use crate::service::jobs::{Candidate, Detail, Handover, Job, JobRow, JobView};
use crate::service::library::Switched;
use rusqlite::params;
use std::collections::BTreeSet;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;

#[tauri::command]
pub async fn jobs(lib: Lib<'_>) -> Result<Vec<JobRow>> {
    work(&lib, |l| l.job_rows()).await
}
#[tauri::command]
pub async fn new_job(lib: Lib<'_>, name: String) -> Result<i64> {
    work(&lib, move |l| l.new_job(&super::marks::named(&name)?, false)).await
}

/// A small invented client, so the whole job can be tried before any real file is added.
#[tauri::command]
pub async fn sample_job(lib: Lib<'_>, app: AppHandle) -> Result<i64> {
    let dir = app.path().resolve("resources/sample-job", tauri::path::BaseDirectory::Resource)
        .map_err(|e| AppError::internal("The sample files are missing. Install Typechest again to bring them back.").detail(e))?;
    work(&lib, move |l| {
        let id = l.new_job("Sample: Harbour Lights festival", true)?;
        if l.job(id)?.data.files.is_empty() {
            let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)?.flatten().map(|f| f.path()).collect();
            files.sort();
            l.job_files(id, &files)?;
            let mut j = l.job(id)?;
            j.data.client = "Harbour Lights (sample)".into();
            j.data.uses = BTreeSet::from([Use::Pdf, Use::Send]);
            l.put_job(&j)?;
        }
        Ok(id)
    })
    .await
}

#[tauri::command]
pub async fn job(lib: Lib<'_>, id: i64) -> Result<JobView> {
    work(&lib, move |l| l.view_job(id)).await
}
#[tauri::command]
pub async fn job_detail(lib: Lib<'_>, id: i64, key: String) -> Result<Detail> {
    work(&lib, move |l| l.job_detail(id, &key)).await
}
#[tauri::command]
pub async fn job_files(lib: Lib<'_>, id: i64, paths: Vec<PathBuf>) -> Result<usize> {
    work(&lib, move |l| l.job_files(id, &paths)).await
}

/// Takes files out of the job. The files themselves are not touched.
#[tauri::command]
pub async fn job_drop_files(lib: Lib<'_>, id: i64, paths: Vec<String>) -> Result<()> {
    work(&lib, move |l| {
        let mut j = l.job(id)?;
        j.data.files.retain(|f| !paths.contains(&f.path));
        l.put_job(&j)?;
        l.job_match(id, None)
    })
    .await
}
/// Ends reading and comparing after the file or font it is at. What was read stays.
#[tauri::command]
pub fn job_halt(lib: Lib<'_>) {
    lib.halt.store(true, std::sync::atomic::Ordering::Relaxed);
}
#[tauri::command]
pub async fn job_match(lib: Lib<'_>, id: i64, key: Option<String>) -> Result<()> {
    work(&lib, move |l| l.job_match(id, key.as_deref())).await
}
#[tauri::command]
pub async fn job_swap(lib: Lib<'_>, id: i64, key: String, face: Option<i64>, was: Option<Candidate>) -> Result<Option<Candidate>> {
    work(&lib, move |l| l.job_swap(id, &key, face, was)).await
}
#[tauri::command]
pub async fn job_fill(lib: Lib<'_>, id: i64) -> Result<Vec<String>> {
    work(&lib, move |l| l.job_fill(id)).await
}
#[tauri::command]
pub async fn job_ready(lib: Lib<'_>, id: i64) -> Result<Switched> {
    work(&lib, move |l| l.job_ready(id)).await
}
#[tauri::command]
pub async fn job_away(lib: Lib<'_>, id: i64) -> Result<Switched> {
    work(&lib, move |l| l.job_away(id)).await
}

#[tauri::command]
pub async fn job_edit(lib: Lib<'_>, id: i64, name: String, client: String, uses: BTreeSet<Use>) -> Result<()> {
    work(&lib, move |l| {
        let mut j = l.job(id)?;
        j.name = super::marks::named(&name)?;
        j.data.client = client.trim().chars().filter(|c| !c.is_control()).take(120).collect();
        j.data.uses = uses;
        l.put_job(&j)
    })
    .await
}

/// Puts the job's fonts away first. Returns the job, for undo.
#[tauri::command]
pub async fn delete_job(lib: Lib<'_>, id: i64) -> Result<Job> {
    work(&lib, move |l| {
        if l.job(id)?.data.ready {
            let off = l.job_away(id)?;
            if let Some(t) = off.refused.first() {
                return Err(AppError::input(format!("{} could not be turned off, so the job was kept.", t.label))
                    .hint("Close programs that use it, then try again."));
            }
        }
        let j = l.job(id)?;
        l.db.with().execute("DELETE FROM jobs WHERE id=?", [id])?;
        Ok(j)
    })
    .await
}
#[tauri::command]
pub async fn restore_job(lib: Lib<'_>, job: Job) -> Result<()> {
    work(&lib, move |l| l.put_job(&job)).await
}

#[tauri::command]
pub async fn job_handover(lib: Lib<'_>, app: AppHandle, id: i64, copies: bool) -> Result<Option<Handover>> {
    let Some(dir) = super::system::ask_folder(&app, "Save the handover in").await? else {
        return Ok(None);
    };
    work(&lib, move |l| l.job_handover(id, &dir, copies)).await.map(Some)
}

/// Opens the folder of the job's last handover. The page never names the path itself.
#[tauri::command]
pub async fn open_handover(lib: Lib<'_>, app: AppHandle, id: i64) -> Result<()> {
    let folder = work(&lib, move |l| Ok(l.job(id)?.data.handovers.first().map(|h| h.folder.clone()))).await?;
    let folder = folder.filter(|f| std::path::Path::new(f).is_dir());
    let folder = folder.ok_or_else(|| AppError::input("That folder is no longer there.").hint("Save the handover again."))?;
    app.opener()
        .open_path(folder, None::<&str>)
        .map_err(|e| AppError::internal("The folder could not be opened.").detail(e))
}

#[tauri::command]
pub async fn owned_licence(lib: Lib<'_>, family: String) -> Result<Option<Owned>> {
    work(&lib, move |l| Ok(l.owned()?.remove(&family))).await
}

/// Saves the user's note about a licence, or removes it. Returns the one before, for undo.
#[tauri::command]
pub async fn set_licence(lib: Lib<'_>, family: String, licence: Option<Owned>) -> Result<Option<Owned>> {
    work(&lib, move |l| {
        let old = l.owned()?.remove(&family);
        let c = l.db.with();
        match licence {
            Some(o) => {
                let day = o.until.as_bytes();
                let dated = day.len() == 10 && day.iter().enumerate().all(|(i, b)| if i == 4 || i == 7 { *b == b'-' } else { b.is_ascii_digit() });
                if !o.until.is_empty() && !dated {
                    return Err(AppError::input("Choose the end date again."));
                }
                c.execute("INSERT OR REPLACE INTO licences VALUES(?,?)", params![family, serde_json::to_string(&o)?])?
            }
            None => c.execute("DELETE FROM licences WHERE family=?", [&family])?,
        };
        Ok(old)
    })
    .await
}

#[tauri::command]
pub async fn pick_proof(app: AppHandle) -> Result<Option<String>> {
    let v = super::system::ask_files(&app, "Choose the receipt or licence", "Receipts and licences", &["pdf", "txt", "png", "jpg", "html", "eml", "docx"]).await?;
    Ok(v.into_iter().next().map(|p| p.to_string_lossy().into_owned()))
}
