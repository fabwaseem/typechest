// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! The library's own data file. Font files are never changed by anything here.
use crate::core::classify::Class;
use crate::core::docs::key;
use crate::core::filter::{Entry, Origin};
use crate::core::meta::{FaceMeta, FileMeta, READER_VERSION};
use crate::core::sfnt::Format;
use crate::error::Result;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

const MIGRATIONS: &[&str] = &["
CREATE TABLE folders(id INTEGER PRIMARY KEY, path TEXT NOT NULL UNIQUE COLLATE NOCASE, origin TEXT NOT NULL, added INTEGER NOT NULL);
CREATE TABLE files(id INTEGER PRIMARY KEY, folder INTEGER NOT NULL REFERENCES folders ON DELETE CASCADE,
  path TEXT NOT NULL UNIQUE COLLATE NOCASE, size INTEGER NOT NULL, mtime INTEGER NOT NULL, hash TEXT NOT NULL,
  format TEXT, problem TEXT, reader INTEGER NOT NULL, added INTEGER NOT NULL);
CREATE INDEX files_folder ON files(folder);
CREATE INDEX files_hash ON files(hash);
CREATE TABLE faces(id INTEGER PRIMARY KEY, file INTEGER NOT NULL REFERENCES files ON DELETE CASCADE, idx INTEGER NOT NULL,
  ident TEXT NOT NULL, meta TEXT NOT NULL, UNIQUE(file, idx));
CREATE TABLE stars(family TEXT PRIMARY KEY);
CREATE TABLE tags(family TEXT NOT NULL, tag TEXT NOT NULL, PRIMARY KEY(family, tag));
CREATE TABLE classes(family TEXT PRIMARY KEY, class TEXT NOT NULL);
CREATE TABLE collections(id INTEGER PRIMARY KEY, name TEXT NOT NULL, filter TEXT NOT NULL);
CREATE TABLE projects(id INTEGER PRIMARY KEY, name TEXT NOT NULL);
CREATE TABLE project_faces(project INTEGER NOT NULL REFERENCES projects ON DELETE CASCADE, ident TEXT NOT NULL,
  label TEXT NOT NULL, face INTEGER, PRIMARY KEY(project, ident));
CREATE TABLE pairings(id INTEGER PRIMARY KEY, name TEXT NOT NULL, data TEXT NOT NULL);
CREATE TABLE activations(key TEXT PRIMARY KEY, label TEXT NOT NULL, name TEXT NOT NULL, copy TEXT NOT NULL,
  state TEXT NOT NULL, session TEXT NOT NULL, keep INTEGER NOT NULL);
CREATE TABLE moves(id INTEGER PRIMARY KEY, source TEXT NOT NULL, target TEXT NOT NULL);
CREATE TABLE settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);
", "
CREATE TABLE jobs(id INTEGER PRIMARY KEY, name TEXT NOT NULL, data TEXT NOT NULL);
CREATE TABLE licences(family TEXT PRIMARY KEY, data TEXT NOT NULL);
"];

pub struct Db(Mutex<Connection>);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    pub id: i64,
    pub path: String,
    pub origin: Origin,
}

pub struct Known {
    pub id: i64,
    pub size: i64,
    pub mtime: i64,
    pub reader: i64,
    pub hash: String,
}

pub struct Read {
    pub path: String,
    pub size: i64,
    pub mtime: i64,
    pub meta: FileMeta,
    /// The file this one was moved from.
    pub was: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BadFile {
    pub id: i64,
    pub folder: i64,
    pub path: String,
    pub problem: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    pub ident: String,
    pub label: String,
    #[serde(default)]
    pub face: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct Activation {
    pub key: String,
    pub label: String,
    pub name: String,
    pub copy: String,
    pub state: String,
    pub session: String,
    pub keep: bool,
}

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

fn text<T: Serialize>(v: &T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(Into::into))
        .unwrap_or_default()
}
fn parse<T: serde::de::DeserializeOwned>(s: String) -> Option<T> {
    serde_json::from_value(serde_json::Value::String(s)).ok()
}

/// How a font is recognised again after it moves or is read afresh.
pub fn ident(m: &FaceMeta) -> String {
    key(if m.ps_name.is_empty() { &m.full_name } else { &m.ps_name })
}

fn entry(id: i64, file: (i64, i64, Origin, String, String, Format, i64), meta: FaceMeta) -> Entry {
    let (file, folder, origin, path, hash, format, added) = file;
    let haystack = [
        meta.family.as_str(),
        &meta.style,
        &meta.ps_name,
        &meta.foundry,
        &meta.designer,
        Path::new(&path).file_name().and_then(|n| n.to_str()).unwrap_or(""),
    ]
    .join(" ")
    .to_lowercase();
    Entry {
        id,
        file,
        folder,
        origin,
        langs: u128::from_str_radix(&meta.langs, 16).unwrap_or(0),
        family_key: meta.family.to_lowercase(),
        haystack,
        path,
        hash,
        format,
        added,
        meta,
    }
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        let c = Connection::open(path)?;
        c.busy_timeout(std::time::Duration::from_secs(5))?;
        c.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON;")?;
        let version: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version as usize > MIGRATIONS.len() {
            return Err(crate::error::AppError::internal(
                "This library was made by a newer version of Typechest.",
            )
            .hint("Install the latest version, then open it again."));
        }
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(version.max(0) as usize) {
            c.execute_batch(&format!("BEGIN; {sql} PRAGMA user_version={}; COMMIT;", i + 1))?;
        }
        Ok(Self(Mutex::new(c)))
    }

    pub fn with(&self) -> MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .with()
            .query_row("SELECT value FROM settings WHERE key=?", [key], |r| r.get(0))
            .optional()?)
    }
    pub fn set(&self, key: &str, value: Option<&str>) -> Result<()> {
        let c = self.with();
        match value {
            Some(v) => c.execute("INSERT OR REPLACE INTO settings VALUES(?,?)", [key, v])?,
            None => c.execute("DELETE FROM settings WHERE key=?", [key])?,
        };
        Ok(())
    }

    pub fn folders(&self) -> Result<Vec<Folder>> {
        let c = self.with();
        let mut s = c.prepare("SELECT id, path, origin FROM folders ORDER BY origin='windows', path")?;
        let rows = s.query_map([], |r| {
            Ok(Folder {
                id: r.get(0)?,
                path: r.get(1)?,
                origin: parse(r.get(2)?).unwrap_or(Origin::Folder),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
    pub fn add_folder(&self, path: &str, origin: Origin) -> Result<i64> {
        let c = self.with();
        c.execute(
            "INSERT OR IGNORE INTO folders(path, origin, added) VALUES(?,?,?)",
            params![path, text(&origin), now()],
        )?;
        Ok(c.query_row("SELECT id FROM folders WHERE path=?", [path], |r| r.get(0))?)
    }

    pub fn known(&self, folder: i64) -> Result<HashMap<String, Known>> {
        let c = self.with();
        let mut s = c.prepare("SELECT path, id, size, mtime, reader, hash FROM files WHERE folder=?")?;
        let rows = s.query_map([folder], |r| {
            Ok((
                r.get(0)?,
                Known { id: r.get(1)?, size: r.get(2)?, mtime: r.get(3)?, reader: r.get(4)?, hash: r.get(5)? },
            ))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Stores freshly read files and returns their fonts. Fonts keep their ids when a file
    /// changes or moves, so projects stay whole.
    pub fn store(&self, folder: &Folder, reads: &[Read]) -> Result<Vec<Entry>> {
        let mut c = self.with();
        let tx = c.transaction()?;
        let mut out = Vec::new();
        for r in reads {
            if let Some(old) = r.was {
                tx.execute("UPDATE files SET path=?, folder=? WHERE id=?", params![r.path, folder.id, old])?;
            }
            store_file(&tx, folder, r, &mut out)?;
        }
        tx.commit()?;
        Ok(out)
    }

    pub fn delete_files(&self, ids: &[i64]) -> Result<()> {
        let mut c = self.with();
        let tx = c.transaction()?;
        for id in ids {
            tx.execute("DELETE FROM files WHERE id=?", [id])?;
        }
        Ok(tx.commit()?)
    }

    pub fn entries(&self) -> Result<Vec<Entry>> {
        let c = self.with();
        let mut s = c.prepare(
            "SELECT a.id, f.id, f.folder, d.origin, f.path, f.hash, f.format, f.added, a.meta
             FROM faces a JOIN files f ON f.id=a.file JOIN folders d ON d.id=f.folder ORDER BY a.id",
        )?;
        let mut rows = s.query([])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            let raw: String = r.get(8)?;
            let (Ok(meta), Some(format)) = (
                serde_json::from_str::<FaceMeta>(&raw),
                r.get::<_, Option<String>>(6)?.and_then(parse),
            ) else {
                continue;
            };
            let origin = parse(r.get(3)?).unwrap_or(Origin::Folder);
            let file = (r.get(1)?, r.get(2)?, origin, r.get(4)?, r.get(5)?, format, r.get(7)?);
            out.push(entry(r.get(0)?, file, meta));
        }
        Ok(out)
    }

    pub fn bad_files(&self) -> Result<Vec<BadFile>> {
        let c = self.with();
        let mut s = c.prepare("SELECT id, folder, path, problem FROM files WHERE problem IS NOT NULL ORDER BY path")?;
        let rows = s.query_map([], |r| {
            Ok(BadFile { id: r.get(0)?, folder: r.get(1)?, path: r.get(2)?, problem: r.get(3)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn activations(&self) -> Result<Vec<Activation>> {
        let c = self.with();
        let mut s = c.prepare("SELECT key, label, name, copy, state, session, keep FROM activations ORDER BY label")?;
        let rows = s.query_map([], |r| {
            Ok(Activation {
                key: r.get(0)?,
                label: r.get(1)?,
                name: r.get(2)?,
                copy: r.get(3)?,
                state: r.get(4)?,
                session: r.get(5)?,
                keep: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
    pub fn put_activation(&self, a: &Activation) -> Result<()> {
        self.with().execute(
            "INSERT OR REPLACE INTO activations VALUES(?,?,?,?,?,?,?)",
            params![a.key, a.label, a.name, a.copy, a.state, a.session, a.keep],
        )?;
        Ok(())
    }
    pub fn drop_activation(&self, key: &str) -> Result<()> {
        self.with().execute("DELETE FROM activations WHERE key=?", [key])?;
        Ok(())
    }

    pub fn members(&self) -> Result<Vec<(i64, Member)>> {
        let c = self.with();
        let mut s = c.prepare("SELECT project, ident, label, face FROM project_faces ORDER BY label")?;
        let rows = s.query_map([], |r| {
            Ok((r.get(0)?, Member { ident: r.get(1)?, label: r.get(2)?, face: r.get(3)? }))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Two-column tables, such as family and tag.
    pub fn pairs(&self, sql: &str) -> Result<Vec<(String, String)>> {
        let c = self.with();
        let mut s = c.prepare(sql)?;
        let rows = s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
    pub fn classes(&self) -> Result<HashMap<String, Class>> {
        Ok(self
            .pairs("SELECT family, class FROM classes")?
            .into_iter()
            .filter_map(|(f, c)| Some((f, parse(c)?)))
            .collect())
    }
    pub fn set_class(&self, family: &str, class: Option<Class>) -> Result<()> {
        let c = self.with();
        match class {
            Some(v) => c.execute("INSERT OR REPLACE INTO classes VALUES(?,?)", params![family, text(&v)])?,
            None => c.execute("DELETE FROM classes WHERE family=?", [family])?,
        };
        Ok(())
    }
}

fn store_file(tx: &Transaction, folder: &Folder, r: &Read, out: &mut Vec<Entry>) -> Result<()> {
    let format = r.meta.format.as_ref().map(text);
    tx.prepare_cached(
        "INSERT INTO files(folder, path, size, mtime, hash, format, problem, reader, added) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)
         ON CONFLICT(path) DO UPDATE SET folder=?1, size=?3, mtime=?4, hash=?5, format=?6, problem=?7, reader=?8",
    )?
    .execute(params![folder.id, r.path, r.size, r.mtime, r.meta.hash, format, r.meta.problem, READER_VERSION, now()])?;
    let (id, added): (i64, i64) =
        tx.prepare_cached("SELECT id, added FROM files WHERE path=?")?
            .query_row([&r.path], |x| Ok((x.get(0)?, x.get(1)?)))?;
    tx.prepare_cached("DELETE FROM faces WHERE file=? AND idx NOT IN (SELECT value FROM json_each(?))")?
        .execute(params![id, serde_json::to_string(&r.meta.faces.iter().map(|f| f.index).collect::<Vec<_>>())?])?;
    for m in &r.meta.faces {
        let face: i64 = tx
            .prepare_cached(
                "INSERT INTO faces(file, idx, ident, meta) VALUES(?1,?2,?3,?4)
                 ON CONFLICT(file, idx) DO UPDATE SET ident=?3, meta=?4 RETURNING id",
            )?
            .query_row(params![id, m.index, ident(m), serde_json::to_string(m)?], |x| x.get(0))?;
        if let Some(format) = r.meta.format {
            let file = (id, folder.id, folder.origin, r.path.clone(), r.meta.hash.clone(), format, added);
            out.push(entry(face, file, m.clone()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_older_library_keeps_everything() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.fixtures/test-runs/upgrade");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("library.db");
        let old = Connection::open(&file).unwrap();
        old.execute_batch(&format!("{} PRAGMA user_version=1;", MIGRATIONS[0])).unwrap();
        old.execute_batch(
            "INSERT INTO projects(name) VALUES('Spring'); INSERT INTO stars VALUES('lora'); INSERT INTO tags VALUES('lora','web');
             INSERT INTO activations VALUES('lora','Lora','Lora','x.ttf','on','s',1);",
        )
        .unwrap();
        drop(old);
        for _ in 0..2 {
            let db = Db::open(&file).unwrap();
            let c = db.with();
            for t in ["projects", "stars", "tags", "activations"] {
                assert_eq!(c.query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get::<_, i64>(0)).unwrap(), 1, "{t}");
            }
            assert_eq!(c.query_row("SELECT count(*) FROM jobs", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
        }
        // A library from a newer version is refused, not changed.
        Connection::open(&file).unwrap().execute_batch("PRAGMA user_version=99;").unwrap();
        assert!(Db::open(&file).is_err());
    }
}
