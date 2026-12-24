// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! What a job object does on Windows: a helper cannot outlive the app or use unlimited memory.
use rustix::process::{Resource, Rlimit, getppid, getrlimit, setrlimit};
use std::time::Duration;

/// Called by the helper itself before it reads anything.
pub fn apply() {
    // Address space, which counts more than memory in use. macOS accepts this and ignores it.
    const MOST: u64 = 4 << 30;
    let maximum = getrlimit(Resource::As).maximum;
    let most = maximum.map_or(MOST, |m| m.min(MOST));
    let _ = setrlimit(Resource::As, Rlimit { current: Some(most), maximum });
    // A helper busy with a file does not notice that the app has gone, so this looks for it.
    let parent = getppid();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(2));
            if getppid() != parent {
                std::process::exit(0);
            }
        }
    });
}
