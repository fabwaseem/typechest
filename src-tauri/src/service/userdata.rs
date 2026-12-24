// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Export and import of everything the user made: folders, stars, tags, projects,
//! collections, pairings and settings. Font files themselves are not included.
use super::library::Library;
use crate::core::classify::Class;
use crate::core::filter::Origin;
use crate::db::{Member, now};
use crate::error::{AppError, Result};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UserData {
    pub app: String,
    pub format: u32,
    pub saved: i64,
    pub folders: Vec<String>,
    pub starred: Vec<String>,
    pub tags: BTreeMap<String, Vec<String>>,
    pub classes: BTreeMap<String, Class>,
    pub collections: Vec<(String, serde_json::Value)>,
    pub projects: Vec<(String, Vec<Member>)>,
    pub pairings: Vec<(String, serde_json::Value)>,
    pub settings: BTreeMap<String, String>,
    pub jobs: Vec<(String, serde_json::Value)>,
    pub licences: BTreeMap<String, serde_json::Value>,
}

impl Library {
    pub fn export_data(&self) -> Result<UserData> {
        let json = |v: Vec<(String, String)>| -> Vec<(String, serde_json::Value)> {
            v.into_iter().map(|(n, d)| (n, serde_json::from_str(&d).unwrap_or_default())).collect()
        };
        let mut tags: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (f, t) in self.db.pairs("SELECT family, tag FROM tags ORDER BY tag")? {
            tags.entry(f).or_default().push(t);
        }
        let mut projects: BTreeMap<i64, (String, Vec<Member>)> = self
            .db
            .pairs("SELECT CAST(id AS TEXT), name FROM projects")?
            .into_iter()
            .filter_map(|(i, n)| Some((i.parse().ok()?, (n, vec![]))))
            .collect();
        for (p, m) in self.db.members()? {
            if let Some(x) = projects.get_mut(&p) {
                x.1.push(m);
            }
        }
        Ok(UserData {
            app: "Typechest".into(),
            format: 1,
            saved: now(),
            folders: self.db.folders()?.into_iter().filter(|f| f.origin == Origin::Folder).map(|f| f.path).collect(),
            starred: self.db.pairs("SELECT family, '' FROM stars ORDER BY family")?.into_iter().map(|p| p.0).collect(),
            tags,
            classes: self.db.classes()?.into_iter().collect(),
            collections: json(self.db.pairs("SELECT name, filter FROM collections ORDER BY name")?),
            projects: projects.into_values().collect(),
            pairings: json(self.db.pairs("SELECT name, data FROM pairings ORDER BY id")?),
            jobs: json(self.db.pairs("SELECT name, data FROM jobs ORDER BY id")?),
            licences: json(self.db.pairs("SELECT family, data FROM licences")?).into_iter().collect(),
            settings: self
                .db
                .pairs("SELECT key, value FROM settings")?
                .into_iter()
                // Left by early versions that had licence keys. It means nothing now.
                .filter(|(k, _)| k != "licence")
                .collect(),
        })
    }

    /// Adds what is in the file to what is here. Nothing is removed or replaced.
    pub fn import_data(&self, raw: &str) -> Result<usize> {
        let d: UserData = serde_json::from_str(raw)?;
        if d.app != "Typechest" {
            return Err(AppError::input("This file was not made by Typechest.").hint("Choose a file saved with Export in Settings."));
        }
        if d.format > 1 {
            return Err(AppError::input("This file comes from a newer version of Typechest.").hint("Update Typechest, then import it again."));
        }
        let mut added = 0;
        {
            let mut c = self.db.with();
            let tx = c.transaction()?;
            for f in &d.starred {
                added += tx.execute("INSERT OR IGNORE INTO stars VALUES(?)", [f])?;
            }
            for (f, ts) in &d.tags {
                for t in ts {
                    added += tx.execute("INSERT OR IGNORE INTO tags VALUES(?,?)", [f, t])?;
                }
            }
            for (f, k) in &d.classes {
                let k = serde_json::to_value(k)?;
                added += tx.execute("INSERT OR IGNORE INTO classes VALUES(?,?)", params![f, k.as_str()])?;
            }
            for (table, column, rows) in [("collections", "filter", &d.collections), ("pairings", "data", &d.pairings)] {
                for (n, v) in rows {
                    // Compared as data, because the same filter can be written in another order.
                    let have = tx
                        .prepare(&format!("SELECT {column} FROM {table} WHERE name=?"))?
                        .query_map([n], |r| r.get::<_, String>(0))?
                        .flatten()
                        .any(|raw| serde_json::from_str::<serde_json::Value>(&raw).is_ok_and(|x| &x == v));
                    if !have {
                        added += tx.execute(&format!("INSERT INTO {table}(name, {column}) VALUES(?1, ?2)"), params![n, v.to_string()])?;
                    }
                }
            }
            for (n, ms) in &d.projects {
                added += tx.execute("INSERT INTO projects(name) SELECT ?1 WHERE NOT EXISTS(SELECT 1 FROM projects WHERE name=?1)", [n])?;
                let id: i64 = tx.query_row("SELECT id FROM projects WHERE name=? ORDER BY id LIMIT 1", [n], |r| r.get(0))?;
                for m in ms {
                    // Ids belong to the other library. The name finds the font here.
                    added += tx.execute(
                        "INSERT OR IGNORE INTO project_faces VALUES(?,?,?,NULL)",
                        params![id, m.ident, m.label],
                    )?;
                }
            }
            for (n, v) in &d.jobs {
                // What is on, and where packages were saved, belongs to the other PC.
                let Ok(mut j) = serde_json::from_value::<super::jobs::Data>(v.clone()) else { continue };
                (j.on, j.ready, j.handovers) = (vec![], false, vec![]);
                added += tx.execute(
                    "INSERT INTO jobs(name, data) SELECT ?1, ?2 WHERE NOT EXISTS(SELECT 1 FROM jobs WHERE name=?1)",
                    params![n, serde_json::to_string(&j)?],
                )?;
            }
            for (f, v) in &d.licences {
                if serde_json::from_value::<crate::core::rights::Owned>(v.clone()).is_ok() {
                    added += tx.execute("INSERT OR IGNORE INTO licences VALUES(?,?)", params![f, v.to_string()])?;
                }
            }
            tx.commit()?;
        }
        for f in &d.folders {
            if std::path::Path::new(f).is_dir() {
                self.db.add_folder(f, Origin::Folder)?;
            }
        }
        self.remark()?;
        Ok(added)
    }
}
