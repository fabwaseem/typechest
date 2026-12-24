// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! The open library: catalogue in memory, database on disk, helpers and activation.
use super::activation::{Activator, Item, Tidied};
use crate::core::classify::Class;
use crate::core::filter::{self, Entry, Facets, Family, Filter, Marks, Origin};
use crate::core::meta::{Axis, Sheet};
use crate::core::sfnt::{Format, Problem};
use crate::core::{classify::Embedding, classify::Licence, langs};
use crate::db::{Db, Folder, Member, now};
use crate::error::{AppError, ErrorKind, Result};
use crate::platform::{FontSystem, NAME};
use crate::worker::{Pool, Request};
use rusqlite::params;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, PoisonError, RwLock, RwLockReadGuard};
use std::time::Duration;

pub const PATIENCE: Duration = Duration::from_secs(20);
const RECENT: i64 = 30 * 86_400_000;

#[derive(Default)]
pub struct Catalog {
    pub entries: BTreeMap<i64, Arc<Entry>>,
    pub marks: Marks,
}

pub struct Library {
    pub dir: PathBuf,
    pub db: Arc<Db>,
    pub pool: Pool,
    pub system: Arc<dyn FontSystem>,
    pub activator: Activator,
    pub catalog: RwLock<Catalog>,
    pub stop: AtomicBool,
    pub scanning: Mutex<()>,
    /// One search for stand-ins at a time, so an older one never overwrites a newer.
    pub matching: Mutex<()>,
    /// Set by “Stop” while client files are read or letters compared.
    pub halt: AtomicBool,
    pub started: Tidied,
}

pub fn active_key(e: &Entry) -> String {
    format!("{}:{}", e.hash, e.meta.index)
}

pub fn label(e: &Entry) -> String {
    format!("{} {}", e.meta.family, e.meta.style)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FaceRow {
    pub id: i64,
    pub family: String,
    pub family_key: String,
    pub style: String,
    pub full_name: String,
    pub ps_name: String,
    pub weight: u16,
    pub width: f32,
    pub italic: bool,
    pub class: Class,
    pub foundry: String,
    pub licence: Licence,
    pub embedding: Embedding,
    pub axes: Vec<Axis>,
    pub features: String,
    pub sample: Option<String>,
    pub glyphs: u32,
    pub version: String,
    pub format: Format,
    pub origin: Origin,
    pub path: String,
    /// Changes when the file's contents do, so previews are never stale.
    pub stamp: String,
    pub active: bool,
    pub problems: Vec<Problem>,
}

pub fn row(e: &Entry, marks: &Marks) -> FaceRow {
    let m = &e.meta;
    FaceRow {
        id: e.id,
        family: m.family.clone(),
        family_key: e.family_key.clone(),
        style: m.style.clone(),
        full_name: m.full_name.clone(),
        ps_name: m.ps_name.clone(),
        weight: m.weight,
        width: m.width,
        italic: m.italic,
        class: marks.class(e),
        foundry: m.foundry.clone(),
        licence: m.licence,
        embedding: m.embedding,
        axes: m.axes.clone(),
        features: m.features.clone(),
        sample: m.sample.clone(),
        glyphs: m.glyphs,
        version: m.version.clone(),
        format: e.format,
        origin: e.origin,
        path: e.path.clone(),
        stamp: e.hash.get(..12).unwrap_or("").into(),
        active: marks.active.contains(&e.id),
        problems: m.problems.clone(),
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub families: Vec<Family>,
    pub faces: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Named {
    pub id: i64,
    pub name: String,
    pub count: usize,
    pub active: usize,
    /// Fonts that are no longer in the library.
    pub missing: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Collection {
    pub id: i64,
    pub name: String,
    pub filter: serde_json::Value,
    pub count: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderInfo {
    #[serde(flatten)]
    pub folder: Folder,
    pub count: usize,
    pub online: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub all: usize,
    pub active: usize,
    pub windows: usize,
    pub starred: usize,
    pub recent: usize,
    pub folders: Vec<FolderInfo>,
    pub projects: Vec<Named>,
    pub collections: Vec<Collection>,
    pub tags: Vec<(String, usize)>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Trouble {
    pub id: i64,
    pub label: String,
    pub reason: String,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Switched {
    /// Fonts that changed, for undo.
    pub changed: Vec<i64>,
    /// Would clash with a font Windows already has. Off unless the user insists.
    pub clashes: Vec<Trouble>,
    /// Damaged, or refused by Windows.
    pub refused: Vec<Trouble>,
}

impl Library {
    pub fn open(dir: PathBuf, program: PathBuf, system: Arc<dyn FontSystem>) -> Result<Self> {
        std::fs::create_dir_all(&dir)?;
        let dir = std::path::absolute(&dir)?;
        let db = Arc::new(Db::open(&dir.join("library.db"))?);
        let activator = Activator::new(db.clone(), system.clone(), dir.join("active"));
        let started = activator.tidy()?;
        let cores = std::thread::available_parallelism().map_or(4, usize::from);
        let lib = Self {
            pool: Pool::new(program, (cores / 2).clamp(2, 6)),
            dir,
            db,
            system,
            activator,
            catalog: RwLock::default(),
            stop: AtomicBool::new(false),
            scanning: Mutex::new(()),
            matching: Mutex::new(()),
            halt: AtomicBool::new(false),
            started,
        };
        lib.reload()?;
        Ok(lib)
    }

    pub fn read(&self) -> RwLockReadGuard<'_, Catalog> {
        self.catalog.read().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn reload(&self) -> Result<()> {
        let entries = self.db.entries()?.into_iter().map(|e| (e.id, Arc::new(e))).collect();
        self.catalog.write().unwrap_or_else(PoisonError::into_inner).entries = entries;
        self.remark()
    }

    /// Reads stars, tags, projects and active fonts again after a change.
    pub fn remark(&self) -> Result<()> {
        let mut marks = Marks {
            starred: self.db.pairs("SELECT family, '' FROM stars")?.into_iter().map(|p| p.0).collect(),
            classes: self.db.classes()?,
            ..Marks::default()
        };
        for (f, t) in self.db.pairs("SELECT family, tag FROM tags ORDER BY tag")? {
            marks.tags.entry(f).or_default().push(t);
        }
        let members = self.db.members()?;
        let on: HashSet<String> = self.activator.active()?.into_iter().map(|a| a.key).collect();
        let mut c = self.catalog.write().unwrap_or_else(PoisonError::into_inner);
        marks.active = c
            .entries
            .values()
            .filter(|e| e.origin != Origin::Windows && on.contains(&active_key(e)))
            .map(|e| e.id)
            .collect();
        let wanted: HashSet<&str> = members.iter().map(|m| m.1.ident.as_str()).collect();
        let mut by_ident: HashMap<String, Vec<i64>> = HashMap::new();
        if !wanted.is_empty() {
            for e in c.entries.values() {
                let i = crate::db::ident(&e.meta);
                if wanted.contains(i.as_str()) {
                    by_ident.entry(i).or_default().push(e.id);
                }
            }
        }
        for (p, m) in &members {
            let set = marks.projects.entry(*p).or_default();
            if let Some(ids) = by_ident.get(&m.ident) {
                // The font that was added, or another copy of it when that one is gone.
                let exact = m.face.filter(|f| ids.contains(f));
                let own = ids.iter().find(|i| c.entries.get(i).is_some_and(|e| e.origin != Origin::Windows));
                set.extend(exact.or(own.copied()).or(ids.first().copied()));
            }
        }
        c.marks = marks;
        Ok(())
    }

    fn recent_after() -> i64 {
        now() - RECENT
    }

    pub fn find(&self, f: &Filter, sort: &str) -> Found {
        let c = self.read();
        let after = Self::recent_after();
        let hits: Vec<_> = c
            .entries.values()
            .filter(|e| filter::in_scope(e, &f.scope, &c.marks, after) && filter::matches(e, f, &c.marks))
            .collect();
        let mut families = filter::group(hits.iter().map(|e| e.as_ref()), &c.marks, sort);
        if f.scope == "recent" && sort == "name" {
            families.sort_by_key(|f| std::cmp::Reverse(f.added));
        }
        Found { faces: hits.len(), families }
    }

    pub fn facets(&self, scope: &str) -> Facets {
        let c = self.read();
        let after = Self::recent_after();
        filter::facets(
            c.entries.values().map(AsRef::as_ref).filter(|e| filter::in_scope(e, scope, &c.marks, after)),
            &c.marks,
        )
    }

    pub fn rows(&self, ids: &[i64]) -> Vec<FaceRow> {
        let c = self.read();
        ids.iter()
            .filter_map(|id| c.entries.get(id))
            .map(|e| row(e, &c.marks))
            .collect()
    }

    /// Every visible face of a family, the user's own before those in Windows.
    pub fn family(&self, name: &str) -> Vec<FaceRow> {
        let c = self.read();
        let mut out: Vec<_> = c.entries.values().filter(|e| e.family_key == name).map(|e| row(e, &c.marks)).collect();
        out.sort_by_key(|r| (r.origin == Origin::Windows, r.width as u32, r.weight, r.italic));
        out
    }

    pub fn entry(&self, id: i64) -> Result<Arc<Entry>> {
        let c = self.read();
        c.entries
            .get(&id)
            .cloned()
            .ok_or_else(|| AppError::input("That font is no longer in the library.").hint("Refresh the list and choose it again."))
    }

    pub fn overview(&self) -> Result<Overview> {
        let folders = self.db.folders()?;
        let members = self.db.members()?;
        let (projects, collections) = {
            let db = self.db.with();
            let mut s = db.prepare("SELECT id, name FROM projects ORDER BY name COLLATE NOCASE")?;
            let p: Vec<(i64, String)> =
                s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
            let mut s = db.prepare("SELECT id, name, filter FROM collections ORDER BY name COLLATE NOCASE")?;
            let k: Vec<(i64, String, String)> = s
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<rusqlite::Result<_>>()?;
            (p, k)
        };
        let c = self.read();
        let after = Self::recent_after();
        let fonts = |scope: &str| c.entries.values().filter(|e| filter::in_scope(e, scope, &c.marks, after)).count();
        let mut per_folder: HashMap<i64, usize> = HashMap::new();
        let mut windows = 0;
        for e in c.entries.values() {
            *per_folder.entry(e.folder).or_default() += 1;
            windows += usize::from(e.origin == Origin::Windows);
        }
        let mut tags: BTreeMap<String, usize> = BTreeMap::new();
        for t in c.marks.tags.values().flatten() {
            *tags.entry(t.clone()).or_default() += 1;
        }
        Ok(Overview {
            all: c.entries.values().filter(|e| e.origin != Origin::Windows).count(),
            active: c.marks.active.iter().filter_map(|i| c.entries.get(i)).map(|e| active_key(e)).collect::<HashSet<_>>().len(),
            windows,
            starred: fonts("starred"),
            recent: fonts("recent"),
            folders: folders
                .into_iter()
                .map(|f| FolderInfo {
                    count: per_folder.get(&f.id).copied().unwrap_or(0),
                    online: f.origin == Origin::Windows || Path::new(&f.path).is_dir(),
                    folder: f,
                })
                .collect(),
            projects: projects
                .into_iter()
                .map(|(id, name)| {
                    let set = c.marks.projects.get(&id);
                    let count = set.map_or(0, HashSet::len);
                    Named {
                        id,
                        name,
                        count,
                        active: set.map_or(0, |s| {
                            s.iter()
                                .filter(|i| {
                                    c.marks.active.contains(i)
                                        || c.entries.get(i).is_some_and(|e| e.origin == Origin::Windows)
                                })
                                .count()
                        }),
                        missing: members.iter().filter(|m| m.0 == id).count().saturating_sub(count),
                    }
                })
                .collect(),
            collections: collections
                .into_iter()
                .filter_map(|(id, name, raw)| {
                    let filter: Filter = serde_json::from_str(&raw).ok()?;
                    let count = c
                        .entries.values()
                        .filter(|e| filter::in_scope(e, &filter.scope, &c.marks, after) && filter::matches(e, &filter, &c.marks))
                        .map(|e| e.family_key.as_str())
                        .collect::<HashSet<_>>()
                        .len();
                    Some(Collection { id, name, count, filter: serde_json::from_str(&raw).ok()? })
                })
                .collect(),
            tags: tags.into_iter().collect(),
        })
    }

    pub fn keep_active(&self) -> bool {
        self.db.setting("keepActive").ok().flatten().is_none_or(|v| v != "false")
    }

    /// Turns fonts on for the current user. Clashing fonts are reported, not turned on,
    /// unless `force` is set. Damaged fonts are never turned on.
    pub fn activate(&self, ids: &[i64], force: bool) -> Result<Switched> {
        let mut out = Switched::default();
        let keep = self.keep_active();
        let (picked, taken) = {
            let c = self.read();
            let mut picked = Vec::new();
            let mut seen = HashSet::new();
            for e in ids.iter().filter_map(|i| c.entries.get(i)) {
                if e.origin != Origin::Windows && !c.marks.active.contains(&e.id) && seen.insert(active_key(e)) {
                    picked.push(e.clone());
                }
            }
            // PostScript names already in use, and by what.
            let mut taken: HashMap<String, String> = HashMap::new();
            for e in c.entries.values() {
                if e.origin == Origin::Windows {
                    taken.insert(crate::db::ident(&e.meta), format!("{NAME} already has this font installed."));
                } else if c.marks.active.contains(&e.id) {
                    taken
                        .entry(crate::db::ident(&e.meta))
                        .or_insert_with(|| format!("Another copy is on, version {}.", short_version(&e.meta.version)));
                }
            }
            (picked, taken)
        };
        let mut taken = taken;
        for e in picked {
            let trouble = |reason: String| Trouble { id: e.id, label: label(&e), reason };
            if let Some(p) = e.meta.problems.iter().find(|p| p.severity == crate::core::sfnt::Severity::Damaged) {
                out.refused.push(trouble(p.text.clone()));
                continue;
            }
            let ident = crate::db::ident(&e.meta);
            if !force && let Some(why) = taken.get(&ident) {
                out.clashes.push(trouble(why.clone()));
                continue;
            }
            match self.switch_on(&e, keep) {
                Ok(()) => {
                    taken.insert(ident, "Another copy of this font was just turned on.".into());
                    out.changed.push(e.id);
                }
                // Windows gives no reason, but the check often has one.
                Err(x) => out.refused.push(trouble(match e.meta.problems.first() {
                    Some(p) if x.kind == ErrorKind::Font => format!("{} {}", x.message, p.text),
                    _ => x.message,
                })),
            }
        }
        if !out.changed.is_empty() {
            self.activator.announce();
        }
        self.remark()?;
        Ok(out)
    }

    fn switch_on(&self, e: &Entry, keep: bool) -> Result<()> {
        let now_hash = blake3::hash(&std::fs::read(&e.path)?).to_hex().to_string();
        if now_hash != e.hash {
            return Err(AppError::input("The file changed since it was indexed. Scan the folder again, then turn it on."));
        }
        let (_, font) = self
            .pool
            .call(&Request::Standalone { path: PathBuf::from(&e.path), index: e.meta.index }, PATIENCE)
            .map_err(|f| AppError::new(ErrorKind::Font, f.text()))?;
        self.activator.on(&Item { key: active_key(e), label: label(e) }, &font, keep)
    }

    pub fn deactivate(&self, ids: &[i64]) -> Result<Switched> {
        let mut out = Switched::default();
        let picked: Vec<_> = {
            let c = self.read();
            ids.iter()
                .filter(|i| c.marks.active.contains(i))
                .filter_map(|i| c.entries.get(i).cloned())
                .collect()
        };
        let mut seen = HashSet::new();
        for e in picked {
            if !seen.insert(active_key(&e)) {
                continue;
            }
            match self.activator.off(&active_key(&e)) {
                Ok(()) => out.changed.push(e.id),
                Err(x) => out.refused.push(Trouble { id: e.id, label: label(&e), reason: x.message }),
            }
        }
        if !out.changed.is_empty() {
            self.activator.announce();
        }
        self.remark()?;
        Ok(out)
    }

    pub fn sheet(&self, id: i64) -> Result<Sheet> {
        let e = self.entry(id)?;
        self.pool
            .typed(&Request::Sheet { path: PathBuf::from(&e.path), index: e.meta.index }, PATIENCE)
            .map_err(|f| unreadable(&f))
    }

    pub fn add_to_project(&self, project: i64, ids: &[i64]) -> Result<Vec<Member>> {
        let picked: Vec<Member> = {
            let c = self.read();
            ids.iter()
                .filter_map(|i| c.entries.get(i))
                .map(|e| Member { ident: crate::db::ident(&e.meta), label: label(e), face: Some(e.id) })
                .collect()
        };
        let mut added = Vec::new();
        {
            let db = self.db.with();
            for m in picked {
                let n = db.execute(
                    "INSERT OR IGNORE INTO project_faces VALUES(?,?,?,?)",
                    params![project, m.ident, m.label, m.face],
                )?;
                if n > 0 {
                    added.push(m);
                }
            }
        }
        self.remark()?;
        Ok(added)
    }

    pub fn language_names() -> Vec<&'static str> {
        langs::LANGUAGES.iter().map(|l| l.0).collect()
    }
}

pub fn unreadable(f: &crate::worker::Failure) -> AppError {
    AppError::new(ErrorKind::Font, f.text()).hint("Open Check-up to see every file with a problem.")
}

/// “Version 3.019;git-0a5106e0b” becomes “3.019”.
pub fn short_version(v: &str) -> String {
    let v = v.trim().trim_start_matches(|c: char| c.is_alphabetic() || c.is_whitespace());
    let s: String = v.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    if s.is_empty() { "unknown".into() } else { s }
}
