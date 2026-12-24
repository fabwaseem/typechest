// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Indexing. Files are listed first, then read by several helpers at once, and saved in
//! batches so fonts appear while the scan runs. A stopped scan keeps what it has read.
use super::library::{Library, PATIENCE};
use crate::core::filter::Origin;
use crate::core::meta::{FileMeta, READER_VERSION};
use crate::db::{Folder, Known, Read};
use crate::error::{AppError, ErrorKind, Result};
use crate::worker::{Failure, Request};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};

const EXTENSIONS: &[&str] = &["ttf", "otf", "ttc", "otc", "woff", "woff2"];
const BATCH: usize = 250;

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub folder: String,
    /// Zero while the files are still being listed.
    pub total: usize,
    pub done: usize,
    pub fonts: usize,
    pub current: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub files: usize,
    pub read: usize,
    pub fonts: usize,
    pub removed: usize,
    pub damaged: usize,
    /// Folders inside that Windows would not open.
    pub skipped: usize,
    pub stopped: bool,
    pub millis: u64,
}

struct Candidate {
    path: PathBuf,
    size: i64,
    mtime: i64,
}

fn is_font(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONS.contains(&e.to_lowercase().as_str()))
}

fn candidate(path: PathBuf) -> Option<Candidate> {
    let m = std::fs::metadata(&path).ok()?;
    let mtime = m
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as i64);
    m.is_file().then_some(Candidate { path, size: m.len() as i64, mtime })
}

impl Library {
    pub fn scan(&self, folder: &Folder, tell: &(dyn Fn(Progress) + Sync)) -> Result<Summary> {
        let _one = self.scanning.lock().unwrap_or_else(PoisonError::into_inner);
        let started = Instant::now();
        self.stop.store(false, Ordering::Relaxed);
        let mut sum = Summary::default();
        let mut progress = Progress { folder: folder.path.clone(), ..Progress::default() };
        tell(progress.clone());

        let mut files = Vec::new();
        if folder.origin == Origin::Windows {
            // Copies that Typechest turned on are not Windows' own fonts.
            files.extend(
                self.system
                    .installed()
                    .into_iter()
                    .filter(|p| is_font(p) && !p.starts_with(self.activator.dir()))
                    .filter_map(candidate),
            );
        } else {
            if !Path::new(&folder.path).is_dir() {
                return Err(AppError::new(ErrorKind::Io, "This folder cannot be reached right now.")
                    .hint("Connect the drive, then scan again. Its fonts stay in the library until then."));
            }
            let own = self.system.own();
            for item in walkdir::WalkDir::new(&folder.path) {
                if self.stop.load(Ordering::Relaxed) {
                    sum.stopped = true;
                    return Ok(sum);
                }
                match item {
                    Ok(d) if d.path().starts_with(self.activator.dir()) => {}
                    Ok(d) if own.as_ref().is_some_and(|o| d.path().starts_with(o)) => {}
                    Ok(d) if d.file_type().is_file() && is_font(d.path()) => files.extend(candidate(d.into_path())),
                    Ok(_) => {}
                    Err(_) => sum.skipped += 1,
                }
            }
        }
        // One folder inside another must not own the same file twice.
        let elsewhere: HashSet<String> = self
            .read()
            .entries
            .values()
            .filter(|e| e.folder != folder.id)
            .map(|e| e.path.to_lowercase())
            .collect();
        files.retain(|f| !elsewhere.contains(&f.path.to_string_lossy().to_lowercase()));

        sum.files = files.len();
        let known: HashMap<String, Known> =
            self.db.known(folder.id)?.into_iter().map(|(p, k)| (p.to_lowercase(), k)).collect();
        let present: HashSet<String> = files.iter().map(|f| f.path.to_string_lossy().to_lowercase()).collect();
        let mut gone: HashMap<String, i64> = known
            .iter()
            .filter(|(p, _)| !present.contains(*p))
            .map(|(_, k)| (k.hash.clone(), k.id))
            .collect();
        let mut gone_ids: HashSet<i64> = known.iter().filter(|(p, _)| !present.contains(*p)).map(|(_, k)| k.id).collect();
        files.retain(|f| {
            known
                .get(&f.path.to_string_lossy().to_lowercase())
                .is_none_or(|k| k.size != f.size || k.mtime != f.mtime || k.reader != READER_VERSION)
        });
        progress.total = files.len();
        tell(progress.clone());

        let next = AtomicUsize::new(0);
        let broken = AtomicBool::new(false);
        let (send, results) = channel::<(usize, std::result::Result<FileMeta, Failure>)>();
        let outcome: Result<()> = std::thread::scope(|s| {
            for _ in 0..self.pool.limit().min(files.len()) {
                let (send, next, files, broken) = (send.clone(), &next, &files, &broken);
                s.spawn(move || {
                    while !self.stop.load(Ordering::Relaxed) && !broken.load(Ordering::Relaxed) {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(f) = files.get(i) else { return };
                        let r = self.pool.typed(&Request::Index { path: f.path.clone() }, PATIENCE);
                        if send.send((i, r)).is_err() {
                            return;
                        }
                    }
                });
            }
            drop(send);
            let mut batch: Vec<Read> = Vec::new();
            let mut last = Instant::now();
            let mut run = || -> Result<()> {
                loop {
                    let got = results.recv_timeout(Duration::from_millis(200));
                    let end = matches!(got, Err(RecvTimeoutError::Disconnected));
                    if let Ok((i, r)) = got {
                        let f = &files[i];
                        let meta = match r {
                            Ok(m) => m,
                            Err(Failure::Unavailable(e)) => {
                                return Err(AppError::internal("The font reader could not start.").detail(e));
                            }
                            Err(e) => FileMeta { hash: String::new(), format: None, faces: vec![], problem: Some(e.text().into()) },
                        };
                        progress.done += 1;
                        progress.fonts += meta.faces.len();
                        progress.current = f.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        sum.damaged += usize::from(meta.faces.is_empty() || meta.faces.iter().any(|m| m.damaged()));
                        let was = gone.remove(&meta.hash).filter(|_| !meta.hash.is_empty());
                        if let Some(id) = was {
                            gone_ids.remove(&id);
                        }
                        batch.push(Read { path: f.path.to_string_lossy().into_owned(), size: f.size, mtime: f.mtime, meta, was });
                    }
                    if batch.len() >= BATCH || (end && !batch.is_empty()) || (!batch.is_empty() && last.elapsed() > Duration::from_millis(700)) {
                        self.commit(folder, &batch)?;
                        batch.clear();
                    }
                    if last.elapsed() > Duration::from_millis(120) || end {
                        last = Instant::now();
                        tell(progress.clone());
                    }
                    if end {
                        return Ok(());
                    }
                }
            };
            let r = run();
            broken.store(r.is_err(), Ordering::Relaxed);
            r
        });
        self.pool.shrink(1);
        outcome?;
        sum.stopped = self.stop.load(Ordering::Relaxed);
        sum.read = progress.done;
        sum.fonts = progress.fonts;
        // Nothing is forgotten when part of the folder could not be seen.
        if !sum.stopped && sum.skipped == 0 {
            sum.removed = gone_ids.len();
            self.db.delete_files(&gone_ids.into_iter().collect::<Vec<_>>())?;
        }
        self.reload()?;
        sum.millis = started.elapsed().as_millis() as u64;
        Ok(sum)
    }

    fn commit(&self, folder: &Folder, batch: &[Read]) -> Result<()> {
        let fresh = self.db.store(folder, batch)?;
        let mut c = self.catalog.write().unwrap_or_else(PoisonError::into_inner);
        for e in fresh {
            c.entries.insert(e.id, Arc::new(e));
        }
        drop(c);
        self.remark()
    }
}
