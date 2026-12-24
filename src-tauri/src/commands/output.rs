// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
use super::system::{ask_folder, ask_save};
use super::{Lib, work};
use crate::core::css::PairCss;
use crate::core::specimen::Output;
use crate::error::Result;
use crate::service::export::{CssFiles, SpecimenRequest};
use tauri::AppHandle;
use tauri::ipc::Response;

/// Four bytes of page count, then the page as PNG.
#[tauri::command]
pub async fn specimen_preview(lib: Lib<'_>, request: SpecimenRequest, page: usize, dpi: f32) -> Result<Response> {
    let (pages, bytes) = work(&lib, move |l| l.specimen(request, Output::Png { page, dpi: dpi.clamp(36.0, 160.0) })).await?;
    let mut out = (pages as u32).to_le_bytes().to_vec();
    out.extend(bytes);
    Ok(Response::new(out))
}

/// Saves a PDF, or one PNG for each page. Returns the first file written.
#[tauri::command]
pub async fn specimen_save(lib: Lib<'_>, app: AppHandle, request: SpecimenRequest, name: String, png: bool) -> Result<Option<String>> {
    let ext = if png { "png" } else { "pdf" };
    let safe: String = name.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) || c.is_control() { ' ' } else { c }).collect();
    let Some(to) = ask_save(&app, "Save specimen", &format!("{}.{ext}", safe.trim()), if png { "PNG picture" } else { "PDF" }, ext).await? else {
        return Ok(None);
    };
    let shown = to.to_string_lossy().into_owned();
    work(&lib, move |l| {
        if !png {
            let (_, b) = l.specimen(request, Output::Pdf)?;
            return Ok(std::fs::write(&to, b)?);
        }
        let mut page = 0;
        loop {
            let (pages, b) = l.specimen(request.clone(), Output::Png { page, dpi: 300.0 })?;
            let file = if page == 0 {
                to.clone()
            } else {
                let stem = to.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                super::system::parent(&to).join(format!("{stem} page {}.png", page + 1))
            };
            std::fs::write(file, b)?;
            page += 1;
            if page >= pages {
                return Ok(());
            }
        }
    })
    .await?;
    Ok(Some(shown))
}

#[tauri::command]
pub async fn css(lib: Lib<'_>, ids: Vec<i64>, pair: Option<PairCss>) -> Result<CssFiles> {
    work(&lib, move |l| l.css(&ids, pair.as_ref())).await
}

#[tauri::command]
pub async fn css_save(lib: Lib<'_>, app: AppHandle, ids: Vec<i64>, pair: Option<PairCss>) -> Result<Option<String>> {
    let Some(dir) = ask_folder(&app, "Save the CSS and font files in").await? else {
        return Ok(None);
    };
    let shown = dir.to_string_lossy().into_owned();
    work(&lib, move |l| l.save_css(&ids, pair.as_ref(), &dir)).await?;
    Ok(Some(shown))
}
