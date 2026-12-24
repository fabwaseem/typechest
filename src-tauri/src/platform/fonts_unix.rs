// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Per-user fonts on Linux and macOS. Both systems load whatever lies in the user's own font
//! folder, so a font is on while a copy of it lies in Typechest's folder there. Deleting that copy
//! undoes it completely. No administrator rights are used, and no other folder is ever written.
use super::{FontSystem, NAME, home};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub struct System;

/// `~/.local/share/fonts` on Linux and `~/Library/Fonts` on macOS.
fn user_fonts() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        return Some(home()?.join("Library/Fonts"));
    }
    Some(super::data_home()?.join("fonts"))
}

/// The one folder this module writes to.
pub fn own_folder() -> Option<PathBuf> {
    Some(user_fonts()?.join("Typechest"))
}

fn place(file: &Path) -> Option<PathBuf> {
    Some(own_folder()?.join(file.file_name()?))
}

fn output(program: &str, args: &[&str]) -> Option<String> {
    let o = Command::new(program).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

impl FontSystem for System {
    fn load(&self, file: &Path) -> Result<(), String> {
        let refused = |e: std::io::Error| format!("The font could not be placed in your font folder ({e}).");
        let to = place(file).ok_or("Your font folder could not be found.")?;
        let folder = to.parent().ok_or("Your font folder could not be found.")?;
        std::fs::create_dir_all(folder).map_err(refused)?;
        // Written under another name first, so no program ever reads half a font.
        let part = to.with_extension("part");
        let done = std::fs::copy(file, &part).and_then(|_| std::fs::rename(&part, &to));
        if done.is_err() {
            let _ = std::fs::remove_file(&part);
        }
        done.map_err(refused)
    }

    fn unload(&self, file: &Path) -> bool {
        let Some(at) = place(file) else { return true };
        let gone = match std::fs::remove_file(&at) {
            Err(e) => e.kind() == std::io::ErrorKind::NotFound,
            Ok(()) => true,
        };
        // Succeeds only when it is empty.
        if let Some(folder) = own_folder() {
            let _ = std::fs::remove_dir(folder);
        }
        gone
    }

    /// The file is read at every sign-in as long as it lies there.
    fn remember(&self, _: &str, file: &Path) -> Result<(), String> {
        if self.remembered(file) { Ok(()) } else { Err(format!("{NAME} does not have this font.")) }
    }

    fn forget(&self, _: &Path) -> Result<(), String> {
        Ok(())
    }

    fn remembered(&self, file: &Path) -> bool {
        place(file).is_some_and(|p| p.is_file())
    }

    /// macOS watches the folder itself. Fontconfig looks again by itself too, and refreshing its
    /// list now saves the next program the wait.
    fn announce(&self) {
        if cfg!(target_os = "linux")
            && let Some(folder) = user_fonts()
        {
            let _ = output("fc-cache", &[&folder.to_string_lossy()]);
        }
    }

    /// Changes when the computer restarts.
    fn session(&self) -> String {
        let id = if cfg!(target_os = "macos") {
            output("/usr/sbin/sysctl", &["-n", "kern.bootsessionuuid"])
        } else {
            std::fs::read_to_string("/proc/sys/kernel/random/boot_id").ok()
        };
        id.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "unknown".into())
    }

    fn installed(&self) -> Vec<PathBuf> {
        let own = own_folder();
        let listed = if cfg!(target_os = "linux") { output("fc-list", &["--format", "%{file}\\n"]) } else { None };
        let mut out: Vec<PathBuf> = match listed {
            Some(l) => l.lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect(),
            None => self
                .folders()
                .iter()
                .flat_map(|f| walkdir::WalkDir::new(f).into_iter().flatten())
                .filter(|d| d.file_type().is_file())
                .map(walkdir::DirEntry::into_path)
                .collect(),
        };
        out.retain(|p| own.as_ref().is_none_or(|o| !p.starts_with(o)));
        out.sort();
        out.dedup();
        out
    }

    fn own(&self) -> Option<PathBuf> {
        own_folder()
    }

    fn folders(&self) -> Vec<PathBuf> {
        let shared: &[&str] = if cfg!(target_os = "macos") {
            &["/System/Library/Fonts", "/Library/Fonts"]
        } else {
            &["/usr/share/fonts", "/usr/local/share/fonts"]
        };
        shared.iter().map(PathBuf::from).chain(user_fonts()).collect()
    }
}
