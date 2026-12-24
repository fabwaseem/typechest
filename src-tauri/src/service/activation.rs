// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Turning fonts on and off for the current user.
//!
//! Rules that keep this reversible:
//! 1. The system is only ever given a copy inside Typechest's own `active` folder. The user's
//!    file stays free to move, and everything to undo is in one place.
//! 2. The plan is written to the database before the system is touched, so a crash or power cut
//!    at any point is finished or rolled back at the next start.
//! 3. Undoing works from the copy's exact path. Fonts and registry entries made by the system or
//!    other programs never match it.
use crate::db::{Activation, Db};
use crate::error::{AppError, ErrorKind, Result};
use crate::platform::{FontSystem, NAME};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

pub struct Activator {
    db: Arc<Db>,
    system: Arc<dyn FontSystem>,
    dir: PathBuf,
    gate: Mutex<()>,
}

pub struct Item {
    /// Content hash and position, so the same font counts once wherever it is stored.
    pub key: String,
    pub label: String,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Tidied {
    /// Fonts that are off because the last sign-in ended or Windows no longer has them.
    pub ended: Vec<String>,
    /// Changes that were interrupted and have now been undone.
    pub repaired: usize,
}

const TURNING_ON: &str = "turning-on";
const ON: &str = "on";
const TURNING_OFF: &str = "turning-off";

fn font_error(e: impl Into<String>) -> AppError {
    AppError::new(ErrorKind::Font, e).hint("The font file is unchanged. Try again, or restart the computer if it keeps happening.")
}

impl Activator {
    pub fn new(db: Arc<Db>, system: Arc<dyn FontSystem>, dir: PathBuf) -> Self {
        Self { db, system, dir, gate: Mutex::new(()) }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn active(&self) -> Result<Vec<Activation>> {
        Ok(self.db.activations()?.into_iter().filter(|a| a.state == ON).collect())
    }

    /// Turns one font on. `font` is a complete, checked OpenType file.
    pub fn on(&self, item: &Item, font: &[u8], keep: bool) -> Result<()> {
        let _gate = self.gate.lock().unwrap_or_else(PoisonError::into_inner);
        if self.db.activations()?.iter().any(|a| a.key == item.key && a.state == ON) {
            return Ok(());
        }
        std::fs::create_dir_all(&self.dir)?;
        let safe: String = item.key.chars().filter(char::is_ascii_alphanumeric).collect();
        let (head, tail) = (safe.get(..20).unwrap_or(&safe), safe.get(64..).unwrap_or(""));
        let ext = if font.starts_with(b"OTTO") { "otf" } else { "ttf" };
        let copy = self.dir.join(format!("{head}-{tail}.{ext}"));
        let mut a = Activation {
            key: item.key.clone(),
            label: item.label.clone(),
            name: format!("{} (Typechest {head}-{tail})", item.label.replace('\\', " ")),
            copy: copy.to_string_lossy().into_owned(),
            state: TURNING_ON.into(),
            session: self.system.session(),
            keep,
        };
        self.db.put_activation(&a)?;
        let done = std::fs::write(&copy, font)
            .map_err(AppError::from)
            .and_then(|()| self.system.load(&copy).map_err(font_error))
            .and_then(|()| {
                if keep {
                    self.system.remember(&a.name, &copy).map_err(font_error)
                } else {
                    Ok(())
                }
            });
        if let Err(e) = done {
            // Leaves nothing behind. If even that fails, the next start tries again.
            let _ = self.undo(&a);
            return Err(e);
        }
        a.state = ON.into();
        self.db.put_activation(&a)
    }

    pub fn off(&self, key: &str) -> Result<()> {
        let _gate = self.gate.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(mut a) = self.db.activations()?.into_iter().find(|a| a.key == key) else {
            return Ok(());
        };
        a.state = TURNING_OFF.into();
        self.db.put_activation(&a)?;
        self.undo(&a)
    }

    fn undo(&self, a: &Activation) -> Result<()> {
        let copy = Path::new(&a.copy);
        // A damaged database must not be able to point this at another file.
        if copy.parent() != Some(&self.dir) {
            return self.db.drop_activation(&a.key);
        }
        self.system.forget(copy).map_err(font_error)?;
        if !self.system.unload(copy) {
            return Err(font_error(format!("{NAME} is still holding {}.", a.label)));
        }
        match std::fs::remove_file(copy) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                // Off already, but another program still has the copy open. It is deleted at
                // the next start, so the row stays.
                tracing::warn!("{} is deleted later: {e}", a.copy);
                Ok(())
            }
            _ => self.db.drop_activation(&a.key),
        }
    }

    /// Brings the records in line with Windows. Runs at every start.
    pub fn tidy(&self) -> Result<Tidied> {
        let _gate = self.gate.lock().unwrap_or_else(PoisonError::into_inner);
        let mut out = Tidied::default();
        let session = self.system.session();
        for mut a in self.db.activations()? {
            let copy = Path::new(&a.copy);
            if a.state != ON {
                if self.undo(&a).is_ok() {
                    out.repaired += 1;
                }
                continue;
            }
            let present = copy.is_file();
            let alive = if a.keep {
                // Missing when the user removed the font in Windows Settings. That stands.
                self.system.remembered(copy)
            } else {
                a.session == session
            };
            if !present || !alive {
                a.state = TURNING_OFF.into();
                self.db.put_activation(&a)?;
                let _ = self.undo(&a);
                out.ended.push(a.label);
            } else if a.session != session {
                // Windows loads remembered fonts at sign-in. Loading again is harmless and
                // covers the case where it did not.
                let _ = self.system.load(copy);
                a.session.clone_from(&session);
                self.db.put_activation(&a)?;
            }
        }
        // Copies with no record can only be leftovers of an interrupted change.
        let known: Vec<String> = self.db.activations()?.into_iter().map(|a| a.copy).collect();
        if let Ok(files) = std::fs::read_dir(&self.dir) {
            for f in files.flatten().map(|f| f.path()) {
                if !known.iter().any(|k| Path::new(k) == f) {
                    let _ = self.system.forget(&f);
                    if self.system.unload(&f) && std::fs::remove_file(&f).is_ok() {
                        out.repaired += 1;
                    }
                }
            }
        }
        if out != Tidied::default() {
            self.system.announce();
        }
        Ok(out)
    }

    pub fn announce(&self) {
        self.system.announce();
    }

    /// Turns everything off. Returns how many could not be.
    pub fn all_off(&self) -> Result<usize> {
        let mut left = 0;
        for a in self.db.activations()? {
            left += usize::from(self.off(&a.key).is_err());
        }
        self.system.announce();
        Ok(left)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// Windows' side of the arrangement, with faults on request.
    #[derive(Default)]
    pub struct Fake {
        pub loaded: Mutex<BTreeMap<PathBuf, u32>>,
        pub registry: Mutex<BTreeMap<String, PathBuf>>,
        pub session: Mutex<String>,
        pub fail: Mutex<&'static str>,
    }
    impl Fake {
        fn failing(&self, what: &str) -> bool {
            *self.fail.lock().unwrap() == what
        }
    }
    impl FontSystem for Fake {
        fn load(&self, f: &Path) -> std::result::Result<(), String> {
            if self.failing("load") {
                return Err("no".into());
            }
            *self.loaded.lock().unwrap().entry(f.into()).or_default() += 1;
            Ok(())
        }
        fn unload(&self, f: &Path) -> bool {
            if self.failing("unload") {
                return false;
            }
            self.loaded.lock().unwrap().remove(f);
            true
        }
        fn remember(&self, n: &str, f: &Path) -> std::result::Result<(), String> {
            if self.failing("remember") {
                return Err("no".into());
            }
            self.registry.lock().unwrap().insert(n.into(), f.into());
            Ok(())
        }
        fn forget(&self, f: &Path) -> std::result::Result<(), String> {
            self.registry.lock().unwrap().retain(|_, v| v != f);
            Ok(())
        }
        fn remembered(&self, f: &Path) -> bool {
            self.registry.lock().unwrap().values().any(|v| v == f)
        }
        fn announce(&self) {}
        fn session(&self) -> String {
            self.session.lock().unwrap().clone()
        }
        fn installed(&self) -> Vec<PathBuf> {
            vec![]
        }
    }

    /// A folder that is removed again, even when a test fails.
    pub struct Temp(pub PathBuf);
    impl Temp {
        pub fn new(name: &str) -> Self {
            let p = std::env::temp_dir().join(format!("typechest-test-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir_all(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn setup(name: &str) -> (Temp, Arc<Fake>, Activator) {
        let t = Temp::new(name);
        let db = Arc::new(Db::open(&t.0.join("t.db")).unwrap());
        let fake = Arc::new(Fake::default());
        // Something of the user's own, which must survive everything.
        fake.registry.lock().unwrap().insert("Arial (TrueType)".into(), "arial.ttf".into());
        let a = Activator::new(db, fake.clone(), t.0.join("active"));
        (t, fake, a)
    }
    fn item() -> Item {
        Item { key: format!("{}:0", "ab".repeat(32)), label: "Inter Bold".into() }
    }
    fn untouched(f: &Fake, a: &Activator) {
        assert!(f.loaded.lock().unwrap().is_empty());
        assert_eq!(f.registry.lock().unwrap().len(), 1);
        assert!(a.db.activations().unwrap().is_empty());
        assert_eq!(std::fs::read_dir(&a.dir).map_or(0, |d| d.count()), 0);
    }

    #[test]
    fn on_and_off_leave_no_trace() {
        let (_t, f, a) = setup("trace");
        a.on(&item(), b"OTTOx", true).unwrap();
        a.on(&item(), b"OTTOx", true).unwrap();
        assert_eq!(f.loaded.lock().unwrap().values().sum::<u32>(), 1);
        assert_eq!(f.registry.lock().unwrap().len(), 2);
        assert!(a.active().unwrap()[0].copy.ends_with(".otf"));
        a.off(&item().key).unwrap();
        a.off(&item().key).unwrap();
        untouched(&f, &a);
    }

    #[test]
    fn a_refusal_rolls_back() {
        for what in ["load", "remember"] {
            let (_t, f, a) = setup(what);
            *f.fail.lock().unwrap() = what;
            assert!(a.on(&item(), b"x", true).is_err());
            untouched(&f, &a);
        }
    }

    #[test]
    fn a_crash_midway_is_undone_at_the_next_start() {
        let (_t, f, a) = setup("crash");
        a.on(&item(), b"x", true).unwrap();
        for state in [TURNING_ON, TURNING_OFF] {
            a.on(&item(), b"x", true).unwrap();
            let mut row = a.db.activations().unwrap().remove(0);
            row.state = state.into();
            a.db.put_activation(&row).unwrap();
            assert_eq!(a.tidy().unwrap().repaired, 1);
            untouched(&f, &a);
        }
        // A copy written just before the record was lost.
        std::fs::write(a.dir.join("stray.ttf"), b"x").unwrap();
        assert_eq!(a.tidy().unwrap().repaired, 1);
        untouched(&f, &a);
    }

    #[test]
    fn a_stuck_font_is_retried() {
        let (_t, f, a) = setup("stuck");
        a.on(&item(), b"x", true).unwrap();
        *f.fail.lock().unwrap() = "unload";
        assert!(a.off(&item().key).is_err());
        assert!(a.active().unwrap().is_empty());
        *f.fail.lock().unwrap() = "";
        a.tidy().unwrap();
        untouched(&f, &a);
    }

    #[test]
    fn a_new_sign_in_ends_only_temporary_fonts() {
        let (_t, f, a) = setup("session");
        a.on(&item(), b"x", true).unwrap();
        let other = Item { key: format!("{}:1", "cd".repeat(32)), label: "Lora".into() };
        a.on(&other, b"y", false).unwrap();
        f.loaded.lock().unwrap().clear();
        *f.session.lock().unwrap() = "next".into();
        assert_eq!(a.tidy().unwrap().ended, ["Lora"]);
        assert_eq!(a.active().unwrap().len(), 1);
        assert_eq!(f.loaded.lock().unwrap().len(), 1);
        // Removed by the user in Windows Settings.
        f.registry.lock().unwrap().retain(|k, _| k.starts_with("Arial"));
        assert_eq!(a.tidy().unwrap().ended, ["Inter Bold"]);
        untouched(&f, &a);
    }

    #[test]
    fn a_tampered_record_cannot_reach_other_files() {
        let (t, f, a) = setup("tamper");
        let victim = t.0.join("precious.ttf");
        std::fs::write(&victim, b"mine").unwrap();
        a.db.put_activation(&Activation {
            key: "k".into(),
            label: "x".into(),
            name: "x".into(),
            copy: victim.to_string_lossy().into_owned(),
            state: ON.into(),
            session: String::new(),
            keep: true,
        })
        .unwrap();
        a.all_off().unwrap();
        assert!(victim.exists());
        untouched(&f, &a);
    }
}
