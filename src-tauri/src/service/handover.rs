// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! The package that leaves the studio: a report, a list, the font files that may be passed
//! on with their licences, and copies of documents that name the stand-ins.
use super::checkup::free_name;
use super::jobs::{Handover, file_name, licence_word, today};
use super::library::{Library, label, short_version, unreadable};
use crate::core::filter::{Entry, Origin};
use crate::core::rights::{self, Facts, Ruling, Use, Verdict};
use crate::core::sfnt::Format;
use crate::core::specimen::{Output, Report, ReportRow, Spec, SpecFace, Template};
use crate::core::swap;
use crate::db::now;
use crate::error::{AppError, Result};
use crate::worker::Request;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::time::Duration;

fn use_word(u: Use) -> &'static str {
    match u {
        Use::Pdf => "Print or PDF",
        Use::Office => "Editable Office file",
        Use::Web => "Website",
        Use::App => "App or game",
        Use::Send => "Passing on the font file",
    }
}
fn verdict_word(v: Verdict) -> &'static str {
    match v {
        Verdict::Yes => "Allowed",
        Verdict::Check => "Check first",
        Verdict::No => "Not allowed",
    }
}

/// A name that is safe as a file or folder on Windows.
pub fn safe(name: &str) -> String {
    let s: String = name.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) || c.is_control() { ' ' } else { c }).take(80).collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let s = s.trim_end_matches('.').trim();
    let stem = s.split('.').next().unwrap_or("").to_ascii_uppercase();
    let device = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| c.is_ascii_digit()));
    if s.is_empty() || device { format!("Job {s}").trim().into() } else { s.into() }
}

/// One cell. Text that a spreadsheet would run as a formula is made plain.
fn cell(s: &str) -> String {
    let guard = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) { "'" } else { "" };
    format!("\"{guard}{}\"", s.replace('"', "\"\""))
}

impl Library {
    /// Writes the package into a new folder inside `dir` and notes it in the job.
    pub fn job_handover(&self, id: i64, dir: &Path, copies: bool) -> Result<Handover> {
        if !dir.is_dir() {
            return Err(AppError::input("That folder does not exist.").hint("Choose another folder."));
        }
        let j = self.job(id)?;
        if j.data.files.is_empty() {
            return Err(AppError::input("Add the client's files first."));
        }
        let to = free_name(dir, &format!("{} fonts", safe(&j.name)));
        std::fs::create_dir(&to)?;
        let made = self.fill(&j, &to, copies);
        match made {
            Ok(h) => {
                // The job may have changed while the package was written.
                let mut j = self.job(id)?;
                j.data.handovers.insert(0, h.clone());
                j.data.handovers.truncate(20);
                self.put_job(&j)?;
                Ok(h)
            }
            Err(e) => {
                // Only the folder made just now is removed.
                let _ = std::fs::remove_dir_all(&to);
                Err(e)
            }
        }
    }

    fn fill(&self, j: &super::jobs::Job, to: &Path, copies: bool) -> Result<Handover> {
        let (owned, day, words) = (self.owned()?, today(), Self::job_words(j));
        let send = j.data.uses.contains(&Use::Send);
        let mut report = Report {
            title: j.name.clone(),
            client: j.data.client.clone(),
            date: day.clone(),
            files: j.data.files.iter().map(|f| file_name(&f.path)).collect(),
            rows: vec![],
        };
        let mut faces: Vec<SpecFace> = Vec::new();
        let mut csv = String::from("\u{feff}\"Font in the files\",\"Font used\",\"Version\",\"Foundry\",\"Licence\",\"Font file included\",\"Notes\"\r\n");
        let (mut sent, mut kept) = (0, 0);
        let mut done: HashSet<String> = HashSet::new();
        for (key, name, all) in self.job_fonts(j) {
            let Some(e) = all.first() else {
                report.rows.push(ReportRow {
                    used: "Missing. No font was chosen in its place.".into(),
                    name: name.clone(),
                    ..ReportRow::default()
                });
                csv.push_str(&format!("{},\"Missing\",\"\",\"\",\"\",\"No\",\"No font was chosen in its place.\"\r\n", cell(&name)));
                kept += 1;
                continue;
            };
            let m = &e.meta;
            let facts = Facts {
                licence: m.licence,
                embedding: m.embedding,
                windows: e.origin == Origin::Windows,
                owned: owned.get(&e.family_key),
                today: &day,
            };
            let rulings: Vec<Ruling> = j.data.uses.iter().map(|u| rights::rule(*u, &facts)).collect();
            let swapped = j.data.swaps.get(&key);
            let mut used = match swapped {
                Some(s) => {
                    let mut t = format!("Stand-in: {}", label(e));
                    if let Some(w) = s.alike.wght {
                        t.push_str(&format!(" at weight {w:.0}"));
                    }
                    t.push('.');
                    if let Some(l) = s.alike.longer.filter(|_| s.alike.shape.is_some()) {
                        t.push_str(&match l {
                            l if l.abs() < 0.05 => " Text keeps its length.".into(),
                            l if l > 0.0 => format!(" Text runs {l:.1}% longer."),
                            l => format!(" Text runs {:.1}% shorter.", -l),
                        });
                    }
                    t
                }
                None => format!("{}, version {}.", label(e), short_version(&m.version)),
            };
            let may = rulings.iter().find(|r| r.kind == Use::Send).is_some_and(|r| r.verdict == Verdict::Yes);
            let included = send && may;
            for e in all.iter().filter(|_| included) {
                if !done.insert(crate::db::ident(&e.meta)) {
                    continue;
                }
                let folder = to.join("Fonts").join(safe(&m.family));
                std::fs::create_dir_all(&folder)?;
                let file = if e.format == Format::Ttc { format!("{}.ttf", safe(&e.meta.ps_name)) } else { file_name(&e.path) };
                std::fs::write(folder.join(&file), self.font_bytes(e)?)?;
                self.licence_files(e, &folder)?;
                sent += 1;
            }
            if send && !included {
                kept += 1;
                used.push_str(" The font file is not included.");
            }
            let wght = swapped.and_then(|s| s.alike.wght).map(|w| ("wght".to_string(), w));
            faces.push(SpecFace {
                path: e.path.clone(),
                index: m.index,
                family: m.family.clone(),
                style: m.style.clone(),
                note: String::new(),
                axes: wght.into_iter().collect(),
                features: vec![],
                sample: None,
            });
            csv.push_str(&format!(
                "{},{},{},{},{},\"{}\",{}\r\n",
                cell(&name),
                cell(&label(e)),
                cell(&short_version(&m.version)),
                cell(&m.foundry),
                cell(licence_word(m.licence)),
                if included { "Yes" } else { "No" },
                cell(&rulings.iter().map(|r| format!("{}: {}. {}", use_word(r.kind), verdict_word(r.verdict), r.why)).collect::<Vec<_>>().join(" "))
            ));
            report.rows.push(ReportRow {
                used,
                face: Some(faces.len() - 1),
                words: words.get(&key).map(|w| w.split_whitespace().take(8).collect::<Vec<_>>().join(" ")).unwrap_or_default(),
                licence: licence_word(m.licence).into(),
                rulings: rulings.iter().map(|r| (use_word(r.kind).into(), verdict_word(r.verdict).into(), r.why.clone())).collect(),
                name,
            });
        }
        std::fs::write(to.join("Fonts.csv"), csv)?;
        if copies {
            self.copies(j, to)?;
        }
        let spec = Spec {
            template: Template::Report,
            faces,
            text: String::new(),
            paper: "a4".into(),
            ink: "#16181d".into(),
            ground: "#ffffff".into(),
            pairing: None,
            report: Some(report),
        };
        let (_, pdf) = self
            .pool
            .call(&Request::Specimen { spec, output: Output::Pdf }, Duration::from_secs(120))
            .map_err(|f| unreadable(&f))?;
        std::fs::write(to.join("Font report.pdf"), pdf)?;
        Ok(Handover { at: now(), folder: to.to_string_lossy().into_owned(), sent, kept })
    }

    /// The licence that came with the font, or the text stored inside it.
    fn licence_files(&self, e: &Entry, folder: &Path) -> Result<()> {
        let near = Path::new(&e.path).parent();
        let mut any = false;
        for f in near.and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().take(5000) {
            let n = f.file_name().to_string_lossy().to_lowercase();
            let named = ["ofl", "licence", "license", "copying"].iter().any(|w| n.contains(w));
            let text = [".txt", ".md", ".html", ".pdf"].iter().any(|x| n.ends_with(x));
            if named && text && f.metadata().is_ok_and(|m| m.is_file() && m.len() < 5_000_000) {
                let to = folder.join(f.file_name());
                if !to.exists() {
                    std::fs::copy(f.path(), to)?;
                }
                any = true;
            }
        }
        if !any && let Ok(s) = self.sheet(e.id) {
            let text = [&s.copyright, &s.licence_text, &s.licence_url].into_iter().filter(|t| !t.is_empty()).cloned().collect::<Vec<_>>();
            if !text.is_empty() {
                std::fs::write(folder.join("Licence.txt"), text.join("\r\n\r\n"))?;
            }
        }
        Ok(())
    }

    fn copies(&self, j: &super::jobs::Job, to: &Path) -> Result<()> {
        let by: HashMap<String, Entry> = {
            let c = self.read();
            c.entries.values().map(|e| (crate::db::ident(&e.meta), Entry::clone(e))).collect()
        };
        for f in j.data.files.iter().filter(|f| swap::can(&f.kind)) {
            let names: BTreeMap<String, String> = f
                .needs
                .iter()
                .filter_map(|n| {
                    let s = j.data.swaps.get(&super::jobs::need_key(n))?;
                    let e = by.get(&s.ident)?;
                    Some((n.name.clone(), if f.kind == "SVG picture" { e.meta.family.clone() } else { office_name(e, s.alike.wght) }))
                })
                .collect();
            if names.is_empty() {
                continue;
            }
            let ask = Request::Swap { path: f.path.clone().into(), names };
            let (_, new) = self.pool.call(&ask, Duration::from_secs(90)).map_err(|why| {
                AppError::input(format!("{} could not be copied. {}", file_name(&f.path), why.text()))
                    .hint("Nothing was saved. Turn off copies of documents, then try again.")
            })?;
            let folder = to.join("Documents with stand-ins");
            std::fs::create_dir_all(&folder)?;
            std::fs::write(free_name(&folder, &file_name(&f.path)), new)?;
        }
        Ok(())
    }
}

/// The name Word and PowerPoint list. They show each weight of a variable font as a family
/// of its own, apart from regular and bold.
fn office_name(e: &Entry, wght: Option<f32>) -> String {
    let word = match wght.map(|w| w.round() as u32) {
        None => return e.meta.gdi_family.clone(),
        Some(100) => " Thin",
        Some(200) => " ExtraLight",
        Some(300) => " Light",
        Some(500) => " Medium",
        Some(600) => " SemiBold",
        Some(800) => " ExtraBold",
        Some(900) => " Black",
        Some(_) => "",
    };
    format!("{}{word}", e.meta.family)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_and_cells_are_safe() {
        assert_eq!(safe("Spring / Summer: 2027?"), "Spring Summer 2027");
        assert_eq!((safe("con"), safe("..."), safe("COM1.x")), ("Job con".into(), "Job".into(), "Job COM1.x".into()));
        assert_eq!(cell("=HYPERLINK(\"x\")"), "\"'=HYPERLINK(\"\"x\"\")\"");
    }
}
