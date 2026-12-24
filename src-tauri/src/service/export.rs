// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Specimens and CSS.
use super::checkup::free_name;
use super::library::{Library, short_version, unreadable};
use crate::core::classify::Licence;
use crate::core::css::{self, CssFace, PairCss};
use crate::core::sfnt::Format;
use crate::core::specimen::{Output, Pairing, Spec, SpecFace, Template};
use crate::error::{AppError, Result};
use crate::worker::Request;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::Duration;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FacePick {
    pub id: i64,
    #[serde(default)]
    pub axes: Vec<(String, f32)>,
    #[serde(default)]
    pub features: Vec<(String, u32)>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecimenRequest {
    pub template: Template,
    pub faces: Vec<FacePick>,
    pub text: String,
    pub paper: String,
    pub ink: String,
    pub ground: String,
    #[serde(default)]
    pub pairing: Option<Pairing>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CssFiles {
    pub css: String,
    /// Fonts whose licence does not clearly allow use on a website.
    pub check: Vec<String>,
}

impl Library {
    pub fn specimen(&self, r: SpecimenRequest, output: Output) -> Result<(usize, Vec<u8>)> {
        let mut faces = Vec::new();
        for p in &r.faces {
            let e = self.entry(p.id)?;
            let m = &e.meta;
            faces.push(SpecFace {
                path: e.path.clone(),
                index: m.index,
                family: m.family.clone(),
                style: m.style.clone(),
                note: if m.foundry.is_empty() { format!("Version {}", short_version(&m.version)) } else { m.foundry.clone() },
                axes: p.axes.clone(),
                features: p.features.clone(),
                sample: m.sample.clone(),
            });
        }
        let spec = Spec { template: r.template, faces, text: r.text, paper: r.paper, ink: r.ink, ground: r.ground, pairing: r.pairing, report: None };
        let (pages, bytes) = self
            .pool
            .call(&Request::Specimen { spec, output }, Duration::from_secs(120))
            .map_err(|f| unreadable(&f))?;
        Ok((pages.as_u64().unwrap_or(0) as usize, bytes))
    }

    pub fn css(&self, ids: &[i64], pair: Option<&PairCss>) -> Result<CssFiles> {
        let entries = ids.iter().map(|i| self.entry(*i)).collect::<Result<Vec<_>>>()?;
        let names: Vec<String> = entries
            .iter()
            .map(|e| web_name(&e.path, e.format, &e.meta.ps_name))
            .collect();
        let faces: Vec<CssFace> = entries
            .iter()
            .zip(&names)
            .map(|(e, n)| CssFace {
                family: &e.meta.family,
                file_name: n,
                format: match e.format {
                    Format::Woff => "woff",
                    Format::Woff2 => "woff2",
                    Format::Otf => "opentype",
                    Format::Ttf | Format::Ttc => "truetype",
                },
                weight: e.meta.weight,
                width: e.meta.width,
                italic: e.meta.italic,
                axes: &e.meta.axes,
            })
            .collect();
        let mut out = css::font_faces(&faces);
        if let Some(p) = pair {
            out.push('\n');
            out.push_str(&css::pairing(p));
        }
        Ok(CssFiles {
            css: out,
            check: entries
                .iter()
                .filter(|e| matches!(e.meta.licence, Licence::Commercial | Licence::Unknown))
                .map(|e| super::library::label(e))
                .collect(),
        })
    }

    /// Writes `fonts.css` and copies of the fonts into a folder. Existing files stay.
    pub fn save_css(&self, ids: &[i64], pair: Option<&PairCss>, dir: &Path) -> Result<usize> {
        if !dir.is_dir() {
            return Err(AppError::input("That folder does not exist.").hint("Choose another folder."));
        }
        let made = self.css(ids, pair)?;
        for id in ids {
            let e = self.entry(*id)?;
            let to = dir.join(web_name(&e.path, e.format, &e.meta.ps_name));
            if to.exists() {
                continue;
            }
            if e.format == Format::Ttc {
                let (_, b) = self
                    .pool
                    .call(&Request::Standalone { path: e.path.clone().into(), index: e.meta.index }, super::library::PATIENCE)
                    .map_err(|f| unreadable(&f))?;
                std::fs::write(&to, b)?;
            } else {
                std::fs::copy(&e.path, &to)?;
            }
        }
        std::fs::write(free_name(dir, "fonts.css"), made.css)?;
        Ok(ids.len())
    }
}

/// Browsers cannot load collections, so those fonts are saved on their own.
fn web_name(path: &str, format: Format, ps: &str) -> String {
    if format == Format::Ttc {
        let safe: String = ps.chars().filter(|c| c.is_alphanumeric() || "-_".contains(*c)).collect();
        return format!("{safe}.ttf");
    }
    Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}
