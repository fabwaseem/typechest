// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Notices when fonts are added to or removed from a library folder while the app is open.
use notify::{RecursiveMode, Watcher};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;

pub struct Watch {
    watcher: notify::RecommendedWatcher,
    paths: HashSet<PathBuf>,
}

impl Watch {
    /// `changed` runs with the affected folders once things have been quiet for a moment.
    pub fn new(changed: impl Fn(HashSet<PathBuf>) + Send + 'static) -> notify::Result<Self> {
        let (send, events) = channel::<PathBuf>();
        let watcher = notify::recommended_watcher(move |e: notify::Result<notify::Event>| {
            if let Ok(e) = e
                && !e.kind.is_access()
            {
                for p in e.paths {
                    let _ = send.send(p);
                }
            }
        })?;
        std::thread::spawn(move || {
            while let Ok(first) = events.recv() {
                let mut seen = HashSet::from([first]);
                loop {
                    match events.recv_timeout(Duration::from_millis(1500)) {
                        Ok(p) if seen.len() < 100_000 => {
                            seen.insert(p);
                        }
                        Ok(_) => {}
                        Err(RecvTimeoutError::Timeout) => break,
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
                changed(seen);
            }
        });
        Ok(Self { watcher, paths: HashSet::new() })
    }

    pub fn set(&mut self, want: HashSet<PathBuf>) {
        for p in self.paths.difference(&want) {
            let _ = self.watcher.unwatch(p);
        }
        for p in want.difference(&self.paths) {
            // A folder on a drive that is not connected is picked up at the next scan.
            let _ = self.watcher.watch(p, RecursiveMode::Recursive);
        }
        self.paths = want;
    }
}
