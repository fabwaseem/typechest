// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Damaged fonts, duplicate files and clashing versions. Nothing is changed unless the user
//! asks, and then only by moving copies aside, which can be undone.
use super::library::{Library, short_version};
use crate::core::filter::{Entry, Origin};
use crate::core::sfnt::Problem;
use crate::db::ident;
use crate::error::{AppError, Result};
use crate::worker::Request;
use rusqlite::params;
use serde::Serialize;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Copy {
    pub file: i64,
    pub face: Option<i64>,
    pub path: String,
    pub origin: Origin,
    pub version: String,
    pub active: bool,
    pub glyphs: u32,
    pub added: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub label: String,
    pub copies: Vec<Copy>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sick {
    pub file: i64,
    pub face: Option<i64>,
    pub label: String,
    pub path: String,
    pub origin: Origin,
    pub problems: Vec<Problem>,
    /// A rebuilt copy could help: only the wrapping is wrong, not the letters.
    pub fixable: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Checkup {
    pub damaged: Vec<Sick>,
    pub flawed: Vec<Sick>,
    pub duplicates: Vec<Group>,
    pub clashes: Vec<Group>,
    pub checked: usize,
}

#[derive(Debug, Serialize)]
pub struct Moved {
    pub ids: Vec<i64>,
    pub failed: Vec<String>,
}

impl Library {
    fn copy(e: &Entry, active: &HashSet<i64>) -> Copy {
        Copy {
            file: e.file,
            face: Some(e.id),
            path: e.path.clone(),
            origin: e.origin,
            version: short_version(&e.meta.version),
            active: active.contains(&e.id),
            glyphs: e.meta.glyphs,
            added: e.added,
        }
    }

    pub fn checkup(&self) -> Result<Checkup> {
        let bad = self.db.bad_files()?;
        let folders = self.db.folders()?;
        let origin = |id: i64| folders.iter().find(|f| f.id == id).map_or(Origin::Folder, |f| f.origin);
        let c = self.read();
        let mut out = Checkup { damaged: vec![], flawed: vec![], duplicates: vec![], clashes: vec![], checked: 0 };
        for b in bad {
            out.damaged.push(Sick {
                file: b.id,
                face: None,
                label: Path::new(&b.path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                origin: origin(b.folder),
                path: b.path,
                problems: vec![Problem::damaged(b.problem)],
                fixable: false,
            });
        }
        let mut by_hash: BTreeMap<&str, Vec<&Arc<Entry>>> = BTreeMap::new();
        let mut by_ident: BTreeMap<String, Vec<&Arc<Entry>>> = BTreeMap::new();
        for e in c.entries.values() {
            out.checked += 1;
            if !e.meta.problems.is_empty() {
                let sick = Sick {
                    file: e.file,
                    face: Some(e.id),
                    label: super::library::label(e),
                    path: e.path.clone(),
                    origin: e.origin,
                    problems: e.meta.problems.clone(),
                    fixable: !e.meta.damaged()
                        && e.origin != Origin::Windows
                        && e.meta.problems.iter().any(|p| p.text.starts_with("Checksums")),
                };
                if e.meta.damaged() { out.damaged.push(sick) } else if e.origin != Origin::Windows { out.flawed.push(sick) }
            }
            if e.meta.index == 0 {
                by_hash.entry(&e.hash).or_default().push(e);
            }
            if !e.meta.damaged() {
                // Damaged fonts are never turned on, so they cannot clash.
                by_ident.entry(ident(&e.meta)).or_default().push(e);
            }
        }
        let own = |v: &[&Arc<Entry>]| v.iter().any(|e| e.origin != Origin::Windows);
        for v in by_hash.values().filter(|v| v.len() > 1 && own(v)) {
            out.duplicates.push(Group {
                label: super::library::label(v[0]),
                copies: v.iter().map(|e| Self::copy(e, &c.marks.active)).collect(),
            });
        }
        for v in by_ident.values() {
            // One of each distinct content. Exact copies are listed as duplicates.
            let mut seen = HashSet::new();
            let distinct: Vec<_> = v.iter().filter(|e| seen.insert((&e.hash, e.meta.index))).copied().collect();
            if distinct.len() > 1 && own(&distinct) {
                out.clashes.push(Group {
                    label: super::library::label(distinct[0]),
                    copies: distinct.iter().map(|e| Self::copy(e, &c.marks.active)).collect(),
                });
            }
        }
        out.duplicates.sort_by_key(|g| g.label.to_lowercase());
        out.clashes.sort_by_key(|g| g.label.to_lowercase());
        Ok(out)
    }

    /// Moves extra copies to a folder the user chose. At least one identical, readable copy
    /// must stay behind for every file, which is checked on disk just before each move.
    pub fn set_aside(&self, files: &[i64], target: &Path) -> Result<Moved> {
        if !target.is_dir() {
            return Err(AppError::input("That folder does not exist.").hint("Choose another folder."));
        }
        let all: Vec<Arc<Entry>> = self.read().entries.values().filter(|e| e.meta.index == 0).cloned().collect();
        let chosen: HashSet<i64> = files.iter().copied().collect();
        let mut out = Moved { ids: vec![], failed: vec![] };
        let mut moved = Vec::new();
        for e in all.iter().filter(|e| chosen.contains(&e.file)) {
            let name = Path::new(&e.path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if e.origin != Origin::Folder {
                out.failed.push(format!("{name} belongs to the system or Typechest and was left alone."));
                continue;
            }
            let intact = |p: &str| std::fs::read(p).is_ok_and(|b| blake3::hash(&b).to_hex().as_str() == e.hash);
            let other = all.iter().any(|o| o.hash == e.hash && o.file != e.file && !chosen.contains(&o.file) && intact(&o.path));
            if !other || !intact(&e.path) {
                out.failed.push(format!("{name} was left alone, because no identical copy would remain."));
                continue;
            }
            let to = free_name(target, &name);
            match move_file(Path::new(&e.path), &to) {
                Ok(()) => {
                    let db = self.db.with();
                    db.execute("INSERT INTO moves(source, target) VALUES(?,?)", params![e.path, to.to_string_lossy()])?;
                    out.ids.push(db.last_insert_rowid());
                    moved.push(e.file);
                }
                Err(x) => out.failed.push(format!("{name} could not be moved: {x}.")),
            }
        }
        self.db.delete_files(&moved)?;
        self.reload()?;
        Ok(out)
    }

    /// Puts moved files back where they were.
    pub fn move_back(&self, ids: &[i64]) -> Result<Vec<String>> {
        let mut failed = Vec::new();
        for id in ids {
            let row: (String, String) = self
                .db
                .with()
                .query_row("SELECT source, target FROM moves WHERE id=?", [id], |r| Ok((r.get(0)?, r.get(1)?)))?;
            let (source, target) = (PathBuf::from(&row.0), PathBuf::from(&row.1));
            if source.exists() {
                failed.push(format!("{} already exists, so the copy stayed where it is.", row.0));
                continue;
            }
            match move_file(&target, &source) {
                Ok(()) => {
                    self.db.with().execute("DELETE FROM moves WHERE id=?", [id])?;
                }
                Err(e) => failed.push(format!("{} could not be moved back: {e}.", row.1)),
            }
        }
        Ok(failed)
    }

    /// Writes a corrected copy next to nothing the user has: always a new file.
    pub fn save_repaired(&self, face: i64, to: &Path) -> Result<()> {
        let e = self.entry(face)?;
        if Path::new(&e.path) == to {
            return Err(AppError::input("Choose a new file name. Typechest never writes over the original."));
        }
        let (_, bytes) = self
            .pool
            .call(&Request::Rebuild { path: PathBuf::from(&e.path), index: e.meta.index }, super::library::PATIENCE)
            .map_err(|f| super::library::unreadable(&f))?;
        Ok(std::fs::write(to, bytes)?)
    }
}

pub fn free_name(dir: &Path, name: &str) -> PathBuf {
    let p = Path::new(name);
    let (stem, ext) = (
        p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
        p.extension().map(|s| format!(".{}", s.to_string_lossy())).unwrap_or_default(),
    );
    (1..)
        .map(|i| dir.join(if i == 1 { name.to_string() } else { format!("{stem} ({i}){ext}") }))
        .find(|p| !p.exists())
        .unwrap_or_else(|| dir.join(name))
}

/// A rename where possible. Across drives, a checked copy and then removal of the source.
fn move_file(from: &Path, to: &Path) -> std::io::Result<()> {
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    let bytes = std::fs::read(from)?;
    std::fs::write(to, &bytes)?;
    if std::fs::read(to)? != bytes {
        let _ = std::fs::remove_file(to);
        return Err(std::io::Error::other("the copy did not match"));
    }
    if let Err(e) = std::fs::remove_file(from) {
        let _ = std::fs::remove_file(to);
        return Err(e);
    }
    Ok(())
}
