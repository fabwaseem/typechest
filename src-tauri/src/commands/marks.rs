// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
use super::{Lib, work};
use crate::core::classify::Class;
use crate::core::filter::Filter;
use crate::db::Member;
use crate::error::{AppError, Result};
use rusqlite::params;
use serde::{Deserialize, Serialize};

pub fn named(name: &str) -> Result<String> {
    let n: String = name.trim().chars().filter(|c| !c.is_control()).take(80).collect();
    if n.is_empty() {
        return Err(AppError::input("Type a name first."));
    }
    Ok(n)
}

#[tauri::command]
pub async fn star(lib: Lib<'_>, families: Vec<String>, on: bool) -> Result<()> {
    work(&lib, move |l| {
        {
            let c = l.db.with();
            for f in &families {
                c.execute(if on { "INSERT OR IGNORE INTO stars VALUES(?)" } else { "DELETE FROM stars WHERE family=?" }, [f])?;
            }
        }
        l.remark()
    })
    .await
}

#[tauri::command]
pub async fn tag(lib: Lib<'_>, families: Vec<String>, tag: String, on: bool) -> Result<()> {
    work(&lib, move |l| {
        let tag = named(&tag)?;
        {
            let c = l.db.with();
            for f in &families {
                c.execute(
                    if on { "INSERT OR IGNORE INTO tags VALUES(?,?)" } else { "DELETE FROM tags WHERE family=? AND tag=?" },
                    [f, &tag],
                )?;
            }
        }
        l.remark()
    })
    .await
}

/// An empty new name deletes the tag. Returns the families that had it.
#[tauri::command]
pub async fn rename_tag(lib: Lib<'_>, from: String, to: Option<String>) -> Result<Vec<String>> {
    work(&lib, move |l| {
        let to = to.map(|t| named(&t)).transpose()?;
        let had: Vec<String> = l
            .read()
            .marks
            .tags
            .iter()
            .filter(|(_, t)| t.contains(&from))
            .map(|(f, _)| f.clone())
            .collect();
        {
            let c = l.db.with();
            if let Some(t) = &to {
                c.execute("INSERT OR IGNORE INTO tags SELECT family, ?1 FROM tags WHERE tag=?2", [t, &from])?;
            }
            if to.as_ref() != Some(&from) {
                c.execute("DELETE FROM tags WHERE tag=?", [&from])?;
            }
        }
        l.remark()?;
        Ok(had)
    })
    .await
}

#[tauri::command]
pub async fn set_class(lib: Lib<'_>, family: String, class: Option<Class>) -> Result<()> {
    work(&lib, move |l| {
        l.db.set_class(&family, class)?;
        l.remark()
    })
    .await
}

#[tauri::command]
pub async fn save_collection(lib: Lib<'_>, id: Option<i64>, name: String, filter: Filter) -> Result<i64> {
    work(&lib, move |l| {
        let (name, raw) = (named(&name)?, serde_json::to_string(&filter)?);
        let c = l.db.with();
        c.execute("INSERT OR REPLACE INTO collections(id, name, filter) VALUES(?,?,?)", params![id, name, raw])?;
        Ok(c.last_insert_rowid())
    })
    .await
}

#[tauri::command]
pub async fn delete_collection(lib: Lib<'_>, id: i64) -> Result<()> {
    work(&lib, move |l| {
        l.db.with().execute("DELETE FROM collections WHERE id=?", [id])?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn save_project(lib: Lib<'_>, id: Option<i64>, name: String) -> Result<i64> {
    work(&lib, move |l| {
        let name = named(&name)?;
        let c = l.db.with();
        if let Some(id) = id {
            c.execute("UPDATE projects SET name=? WHERE id=?", params![name, id])?;
            return Ok(id);
        }
        c.execute("INSERT INTO projects(name) VALUES(?)", [name])?;
        Ok(c.last_insert_rowid())
    })
    .await
}

#[derive(Serialize, Deserialize)]
pub struct Project {
    id: i64,
    name: String,
    members: Vec<Member>,
}

/// Returns everything needed to bring the project back.
#[tauri::command]
pub async fn delete_project(lib: Lib<'_>, id: i64) -> Result<Project> {
    work(&lib, move |l| {
        let members = l.db.members()?.into_iter().filter(|m| m.0 == id).map(|m| m.1).collect();
        let name = {
            let c = l.db.with();
            let name = c.query_row("SELECT name FROM projects WHERE id=?", [id], |r| r.get(0))?;
            c.execute("DELETE FROM projects WHERE id=?", [id])?;
            name
        };
        l.remark()?;
        Ok(Project { id, name, members })
    })
    .await
}

fn put_members(l: &crate::service::library::Library, project: i64, members: &[Member]) -> Result<()> {
    let c = l.db.with();
    for m in members {
        c.execute(
            "INSERT OR IGNORE INTO project_faces VALUES(?,?,?,?)",
            params![project, m.ident, m.label, m.face],
        )?;
    }
    Ok(())
}

#[tauri::command]
pub async fn restore_project(lib: Lib<'_>, project: Project) -> Result<()> {
    work(&lib, move |l| {
        l.db.with().execute(
            "INSERT OR IGNORE INTO projects(id, name) VALUES(?,?)",
            params![project.id, project.name],
        )?;
        put_members(l, project.id, &project.members)?;
        l.remark()
    })
    .await
}

#[tauri::command]
pub async fn project_add(lib: Lib<'_>, project: i64, ids: Vec<i64>, members: Vec<Member>) -> Result<Vec<Member>> {
    work(&lib, move |l| {
        put_members(l, project, &members)?;
        l.add_to_project(project, &ids)
    })
    .await
}

#[tauri::command]
pub async fn project_remove(lib: Lib<'_>, project: i64, idents: Vec<String>) -> Result<Vec<Member>> {
    work(&lib, move |l| {
        let gone: Vec<Member> = l
            .db
            .members()?
            .into_iter()
            .filter(|(p, m)| *p == project && idents.contains(&m.ident))
            .map(|m| m.1)
            .collect();
        {
            let c = l.db.with();
            for m in &gone {
                c.execute("DELETE FROM project_faces WHERE project=? AND ident=?", params![project, m.ident])?;
            }
        }
        l.remark()?;
        Ok(gone)
    })
    .await
}

#[derive(Serialize)]
pub struct Found {
    #[serde(flatten)]
    member: Member,
    present: bool,
}

#[tauri::command]
pub async fn project_members(lib: Lib<'_>, project: i64) -> Result<Vec<Found>> {
    work(&lib, move |l| {
        let members = l.db.members()?;
        let c = l.read();
        let here: std::collections::HashMap<String, i64> = c
            .marks
            .projects
            .get(&project)
            .into_iter()
            .flatten()
            .filter_map(|i| c.entries.get(i))
            .map(|e| (crate::db::ident(&e.meta), e.id))
            .collect();
        Ok(members
            .into_iter()
            .filter(|m| m.0 == project)
            .map(|(_, mut m)| {
                m.face = here.get(&m.ident).copied();
                Found { present: m.face.is_some(), member: m }
            })
            .collect())
    })
    .await
}

#[derive(Serialize)]
pub struct SavedPairing {
    id: i64,
    name: String,
    data: serde_json::Value,
}

#[tauri::command]
pub async fn pairings(lib: Lib<'_>) -> Result<Vec<SavedPairing>> {
    work(&lib, |l| {
        let c = l.db.with();
        let mut s = c.prepare("SELECT id, name, data FROM pairings ORDER BY id DESC")?;
        let rows: Vec<(i64, String, String)> =
            s.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(rows
            .into_iter()
            .filter_map(|(id, name, d)| Some(SavedPairing { id, name, data: serde_json::from_str(&d).ok()? }))
            .collect())
    })
    .await
}

#[tauri::command]
pub async fn save_pairing(lib: Lib<'_>, id: Option<i64>, name: String, data: serde_json::Value) -> Result<i64> {
    work(&lib, move |l| {
        let name = named(&name)?;
        let c = l.db.with();
        c.execute("INSERT OR REPLACE INTO pairings(id, name, data) VALUES(?,?,?)", params![id, name, data.to_string()])?;
        Ok(c.last_insert_rowid())
    })
    .await
}

#[tauri::command]
pub async fn delete_pairing(lib: Lib<'_>, id: i64) -> Result<()> {
    work(&lib, move |l| {
        l.db.with().execute("DELETE FROM pairings WHERE id=?", [id])?;
        Ok(())
    })
    .await
}
