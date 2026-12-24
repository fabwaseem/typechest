// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Everything specific to one operating system. The rest of the app only sees what is here.
#[cfg(windows)]
pub mod chrome;
#[cfg(unix)]
#[path = "fonts_unix.rs"]
pub mod fonts;
#[cfg(windows)]
#[path = "fonts_windows.rs"]
pub mod fonts;
#[cfg(windows)]
pub mod job;
#[cfg(unix)]
pub mod limits;

use std::path::{Path, PathBuf};

/// The system's name, for sentences the user reads.
pub const NAME: &str = if cfg!(windows) {
    "Windows"
} else if cfg!(target_os = "macos") {
    "macOS"
} else {
    "Linux"
};

pub fn home() -> Option<PathBuf> {
    std::env::home_dir().filter(|h| h.is_absolute())
}

/// Where programs keep a user's data. Tauri uses the same place.
pub fn data_home() -> Option<PathBuf> {
    let named = |k: &str| std::env::var_os(k).map(PathBuf::from).filter(|p| p.is_absolute());
    if cfg!(windows) {
        named("APPDATA")
    } else if cfg!(target_os = "macos") {
        Some(home()?.join("Library/Application Support"))
    } else {
        named("XDG_DATA_HOME").or_else(|| Some(home()?.join(".local/share")))
    }
}

/// What activation needs from the operating system. Tests use a stand-in.
pub trait FontSystem: Send + Sync {
    /// Makes a file's fonts available to every program for this sign-in.
    fn load(&self, file: &Path) -> Result<(), String>;
    /// Takes them away again. Returns false if they are still loaded.
    fn unload(&self, file: &Path) -> bool;
    /// Remembers the file for later sign-ins under a name that is not in use.
    fn remember(&self, name: &str, file: &Path) -> Result<(), String>;
    /// Forgets every entry that points at exactly this file.
    fn forget(&self, file: &Path) -> Result<(), String>;
    fn remembered(&self, file: &Path) -> bool;
    /// Tells running programs that the list of fonts changed.
    fn announce(&self);
    /// Differs between sign-ins, or restarts where fonts outlive a sign-in.
    fn session(&self) -> String;
    /// Font files the system itself uses, for the current user and for everyone. Read only.
    fn installed(&self) -> Vec<PathBuf>;
    /// Where fonts that Typechest turned on lie, when that is outside its data folder.
    fn own(&self) -> Option<PathBuf> {
        None
    }
    /// Folders whose fonts `installed` already lists.
    fn folders(&self) -> Vec<PathBuf> {
        vec![]
    }
}
