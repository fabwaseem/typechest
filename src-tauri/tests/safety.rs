// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! The two riskiest promises: no font file can crash the app, and the system is left exactly
//! as it was. These run the real helper processes and really turn fonts on, using only
//! fonts whose names start with “TC Fixture”.
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use typechest_lib::core::filter::{Filter, Origin};
use typechest_lib::core::meta::FileMeta;
use typechest_lib::core::sfnt;
use typechest_lib::platform::{FontSystem, fonts::System};
use typechest_lib::service::activation::Activator;
use typechest_lib::service::library::Library;
use typechest_lib::worker::{Failure, Pool, Request};

const PROGRAM: &str = env!("CARGO_BIN_EXE_typechest");
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../.fixtures")
}
fn pool() -> Pool {
    Pool::new(PROGRAM.into(), 4)
}
fn index(p: &Pool, f: &Path) -> Result<FileMeta, Failure> {
    p.typed(&Request::Index { path: f.into() }, Duration::from_secs(20))
}

/// A library in its own folder. Turns everything off again even when a test panics.
struct Bench {
    dir: PathBuf,
    lib: Option<Library>,
    _turn: MutexGuard<'static, ()>,
}
impl Bench {
    fn new(name: &str) -> Self {
        let turn = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
        let dir = root().join("test-runs").join(name);
        // Left over from a run that was killed.
        if dir.join("library.db").exists() {
            give_back(&dir);
        }
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut b = Self { dir, lib: None, _turn: turn };
        b.reopen();
        b
    }
    fn reopen(&mut self) {
        self.lib = None;
        self.lib = Some(Library::open(self.dir.clone(), PROGRAM.into(), Arc::new(System)).unwrap());
    }
    fn lib(&self) -> &Library {
        self.lib.as_ref().unwrap()
    }
    fn add(&self, folder: &Path) {
        let folder = std::path::absolute(folder).unwrap();
        let id = self.lib().db.add_folder(&folder.to_string_lossy(), Origin::Folder).unwrap();
        self.rescan(id);
    }
    fn rescan(&self, id: i64) -> typechest_lib::service::scan::Summary {
        let f = self.lib().db.folders().unwrap().into_iter().find(|f| f.id == id).unwrap();
        self.lib().scan(&f, &|_| {}).unwrap()
    }
    fn face(&self, name: &str) -> i64 {
        self.lib()
            .read()
            .entries
            .values()
            .find(|e| e.meta.full_name == name)
            .unwrap_or_else(|| panic!("{name} is not in the library"))
            .id
    }
}
impl Drop for Bench {
    fn drop(&mut self) {
        self.lib = None;
        give_back(&self.dir);
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn give_back(dir: &Path) {
    let _ = std::process::Command::new(PROGRAM)
        .arg("--deactivate-all")
        .env("TYPECHEST_DATA_DIR", dir)
        .status();
}

/// Families every program can see, straight from the system.
#[cfg(windows)]
fn families() -> BTreeSet<String> {
    use windows::Win32::Foundation::LPARAM;
    use windows::Win32::Graphics::Gdi::{
        DEFAULT_CHARSET, EnumFontFamiliesExW, GetDC, LOGFONTW, ReleaseDC, TEXTMETRICW,
    };
    unsafe extern "system" fn each(f: *const LOGFONTW, _: *const TEXTMETRICW, _: u32, out: LPARAM) -> i32 {
        // SAFETY: Windows passes a valid font and the set below outlives the call.
        unsafe {
            let name = &(*f).lfFaceName;
            let n = name.iter().position(|c| *c == 0).unwrap_or(name.len());
            (*(out.0 as *mut BTreeSet<String>)).insert(String::from_utf16_lossy(&name[..n]));
        }
        1
    }
    let mut out = BTreeSet::new();
    let ask = LOGFONTW { lfCharSet: DEFAULT_CHARSET, ..Default::default() };
    // SAFETY: the screen's drawing context is released, and `out` lives through the call.
    unsafe {
        let dc = GetDC(None);
        EnumFontFamiliesExW(dc, &ask, Some(each), LPARAM(&raw mut out as isize), 0);
        ReleaseDC(None, dc);
    }
    out
}

#[cfg(unix)]
fn families() -> BTreeSet<String> {
    // macOS needs a moment to notice a change in the font folder.
    #[cfg(target_os = "macos")]
    std::thread::sleep(Duration::from_secs(5));
    let mut ask = if cfg!(target_os = "macos") {
        let mut c = std::process::Command::new("osascript");
        c.args(["-l", "JavaScript", "-e", "ObjC.import('AppKit'); ObjC.deepUnwrap($.NSFontManager.sharedFontManager.availableFontFamilies).join('\\n')"]);
        c
    } else {
        let mut c = std::process::Command::new("fc-list");
        c.args([":", "--format", "%{family[0]}\\n"]);
        c
    };
    let o = ask.output().unwrap();
    assert!(o.status.success(), "{o:?}");
    String::from_utf8_lossy(&o.stdout).lines().map(str::to_string).collect()
}

/// What stays for the next sign-in: files in the app's own part of the user's font folder.
#[cfg(unix)]
fn user_registry() -> BTreeSet<(String, String)> {
    std::fs::read_dir(typechest_lib::platform::fonts::own_folder().unwrap())
        .into_iter()
        .flatten()
        .flatten()
        .map(|f| (f.file_name().to_string_lossy().into_owned(), f.path().to_string_lossy().into_owned()))
        .collect()
}

#[cfg(windows)]
fn user_registry() -> BTreeSet<(String, String)> {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows NT\CurrentVersion\Fonts")
        .map(|k| k.enum_values().flatten().map(|(n, v)| (n, v.to_string())).collect())
        .unwrap_or_default()
}

#[test]
fn damaged_files_are_reported_and_never_crash() {
    let p = pool();
    let mut seen = 0;
    for f in std::fs::read_dir(root().join("set/damaged")).unwrap().flatten() {
        let m = index(&p, &f.path()).unwrap_or_else(|e| panic!("{:?}: {e:?}", f.path()));
        let flawed_only = f.file_name() == "wrong checksum.ttf";
        let damaged = m.problem.is_some() || m.faces.iter().any(|x| x.damaged());
        assert_eq!(damaged, !flawed_only, "{:?}: {m:#?}", f.path());
        assert!(!flawed_only || !m.faces[0].problems.is_empty());
        seen += 1;
    }
    assert_eq!(seen, 10);
    for f in std::fs::read_dir(root().join("set/good")).unwrap().flatten() {
        let m = index(&p, &f.path()).unwrap();
        assert!(m.problem.is_none() && m.faces.iter().all(|x| x.problems.is_empty()), "{:?}: {m:#?}", f.path());
    }
}

/// Thousands of random corruptions of real fonts, read in full by the real helper.
#[test]
fn random_damage_never_escapes() {
    let dir = root().join("test-runs/fuzz");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let bases: Vec<Vec<u8>> = std::fs::read_dir(root().join("set/good"))
        .unwrap()
        .flatten()
        .map(|f| std::fs::read(f.path()).unwrap())
        .collect();
    let p = pool();
    let (mut died, mut reported, mut fine) = (0, 0, 0);
    let totals = Mutex::new((&mut died, &mut reported, &mut fine));
    std::thread::scope(|s| {
        for t in 0..4u64 {
            let (p, bases, dir, totals) = (&p, &bases, &dir, &totals);
            s.spawn(move || {
                let mut x = 0x9E37_79B9_7F4A_7C15u64 ^ (t + 1);
                let mut rand = move |n: usize| {
                    x ^= x << 13;
                    x ^= x >> 7;
                    x ^= x << 17;
                    (x % n.max(1) as u64) as usize
                };
                for i in 0..600 {
                    let mut d = bases[(i + t as usize) % bases.len()].clone();
                    match i % 4 {
                        0 => d.truncate(rand(d.len())),
                        1 => (0..=rand(12)).for_each(|_| {
                            // Headers and directories, where one byte does the most harm.
                            let at = rand(d.len().min(600));
                            d[at] = rand(256) as u8;
                        }),
                        2 => (0..=rand(200)).for_each(|_| {
                            let at = rand(d.len());
                            d[at] = [0, 0xff, 0x7f, 0x80][rand(4)];
                        }),
                        _ => {
                            let (a, n) = (rand(d.len()), rand(4000));
                            let end = (a + n).min(d.len());
                            d[a..end].fill(rand(256) as u8);
                        }
                    }
                    let f = dir.join(format!("{t}.ttf"));
                    std::fs::write(&f, &d).unwrap();
                    let r = index(p, &f);
                    // The other readers see the same file.
                    for q in [
                        Request::Sheet { path: f.clone(), index: 0 },
                        Request::Glyphs { path: f.clone(), index: 0, axes: vec![("wght".into(), 650.0)], start: 0, count: 60, find: String::new() },
                        Request::Rebuild { path: f.clone(), index: 0 },
                    ] {
                        if let Err(Failure::Died(e)) = p.call(&q, Duration::from_secs(20)) {
                            println!("helper lost on {q:?}: {e}");
                            *totals.lock().unwrap().0 += 1;
                        }
                    }
                    let mut n = totals.lock().unwrap();
                    match r {
                        Err(Failure::Died(e)) => {
                            println!("helper lost while indexing: {e}");
                            *n.0 += 1;
                        }
                        Ok(m) if m.problem.is_none() && m.faces.iter().all(|f| f.problems.is_empty()) => *n.2 += 1,
                        _ => *n.1 += 1,
                    }
                }
            });
        }
    });
    let _ = std::fs::remove_dir_all(&dir);
    println!("2400 damaged files: {reported} reported, {fine} still sound, {died} helper restarts");
    // The helpers must still work afterwards.
    let ok = index(&p, &root().join("set/good/TC Fixture One.ttf")).unwrap();
    assert_eq!(ok.faces[0].family, "TC Fixture One");
}

#[test]
fn a_lost_helper_is_replaced() {
    let p = pool();
    for how in ["abort", "overflow", "memory", "hang"] {
        let r = p.call(&Request::Misbehave { how: how.into() }, Duration::from_secs(if how == "hang" { 2 } else { 30 }));
        assert!(matches!(r, Err(Failure::Died(_))), "{how}: {r:?}");
    }
    let r = p.call(&Request::Misbehave { how: "panic".into() }, Duration::from_secs(5));
    assert!(matches!(r, Err(Failure::Refused(_))), "{r:?}");
    assert!(index(&p, &root().join("set/good/TC Fixture One.ttf")).is_ok());
}

#[test]
fn a_closing_app_starts_no_helper() {
    let p = pool();
    p.close();
    let f = root().join("resources/sample/poppins/Poppins-Regular.ttf");
    assert!(matches!(index(&p, &f), Err(Failure::Unavailable(_))));
}

#[test]
fn collections_and_web_fonts_unpack_to_sound_fonts() {
    let p = pool();
    for (f, i) in [("TC Fixture Set.ttc", 0), ("TC Fixture Set.ttc", 1), ("TC Fixture Web.woff", 0), ("Geist web.woff2", 0)] {
        let r = Request::Standalone { path: root().join("set/good").join(f), index: i };
        let (_, b) = p.call(&r, Duration::from_secs(20)).unwrap();
        let face = sfnt::Face::open(&b, 0).unwrap();
        assert!(sfnt::check(&face).is_empty(), "{f}: {:?}", sfnt::check(&face));
    }
}

#[test]
fn the_system_is_left_exactly_as_it_was() {
    let b = Bench::new("activation");
    let (before, registry) = (families(), user_registry());
    assert!(!before.iter().any(|f| f.starts_with("TC Fixture")), "left over from an earlier run");
    b.add(&root().join("set/good"));
    let ids: Vec<i64> = ["TC Fixture One Regular", "TC Fixture Two Bold", "TC Fixture Set Regular", "TC Fixture Set Bold", "TC Fixture Web Regular", "TC Fixture Var Regular"]
        .iter()
        .map(|n| b.face(n))
        .collect();
    let on = b.lib().activate(&ids, false).unwrap();
    assert_eq!((on.changed.len(), on.refused.len(), on.clashes.len()), (6, 0, 0), "{on:?}");
    let during = families();
    for f in ["TC Fixture One", "TC Fixture Two", "TC Fixture Set", "TC Fixture Web", "TC Fixture Var"] {
        assert!(during.contains(f), "the system does not see {f}");
    }
    assert_eq!(user_registry().len(), registry.len() + 6);
    assert_eq!(b.lib().find(&Filter { scope: "active".into(), ..Default::default() }, "name").faces, 6);

    let off = b.lib().deactivate(&ids[..2]).unwrap();
    assert_eq!(off.changed.len(), 2);
    assert!(!families().contains("TC Fixture One"));
    assert!(families().contains("TC Fixture Set"));

    b.lib().activator.all_off().unwrap();
    assert_eq!(families(), before);
    assert_eq!(user_registry(), registry);
    assert_eq!(std::fs::read_dir(b.lib().activator.dir()).unwrap().count(), 0);
}

/// The app is killed while fonts are on. The next start keeps them, and the uninstaller's
/// command clears them.
#[test]
fn fonts_survive_a_crash_and_the_uninstaller_clears_them() {
    let mut b = Bench::new("crash");
    let (before, registry) = (families(), user_registry());
    b.add(&root().join("set/good"));
    let id = b.face("TC Fixture One Regular");
    b.lib().activate(&[id], false).unwrap();
    b.reopen();
    assert!(b.lib().started.ended.is_empty() && b.lib().read().marks.active.contains(&id));
    // Interrupted halfway through turning on.
    b.lib().db.with().execute("UPDATE activations SET state='turning-on'", []).unwrap();
    b.reopen();
    assert_eq!(b.lib().started.repaired, 1);
    assert_eq!((families(), user_registry()), (before.clone(), registry.clone()));

    b.lib().activate(&[id], false).unwrap();
    assert!(families().contains("TC Fixture One"));
    b.lib = None;
    give_back(&b.dir);
    assert_eq!((families(), user_registry()), (before, registry));
}

#[test]
fn damaged_and_clashing_fonts_are_not_turned_on() {
    let b = Bench::new("refusals");
    let before = families();
    b.add(&root().join("set/damaged"));
    b.add(&root().join("set/copies"));
    let damaged: Vec<i64> = b.lib().read().entries.values().filter(|e| e.meta.damaged()).map(|e| e.id).collect();
    assert!(damaged.len() >= 3);
    let r = b.lib().activate(&damaged, true).unwrap();
    assert_eq!((r.changed.len(), r.refused.len()), (0, damaged.len()));

    let versions: Vec<i64> = b.lib().read().entries.values().filter(|e| e.meta.family == "TC Fixture One").map(|e| e.id).collect();
    assert_eq!(versions.len(), 2);
    let r = b.lib().activate(&versions, false).unwrap();
    assert_eq!((r.changed.len(), r.clashes.len()), (1, 1), "{r:?}");
    b.lib().activator.all_off().unwrap();
    assert_eq!(families(), before);
}

/// Turning off never reaches a file outside the app's own folder.
#[test]
fn only_our_own_copies_are_ever_removed() {
    let b = Bench::new("own-copies");
    let source = std::path::absolute(root().join("set/good/TC Fixture One.ttf")).unwrap();
    let bytes = std::fs::read(&source).unwrap();
    b.add(&root().join("set/good"));
    let id = b.face("TC Fixture One Regular");
    b.lib().activate(&[id], false).unwrap();
    b.lib().deactivate(&[id]).unwrap();
    assert_eq!(std::fs::read(&source).unwrap(), bytes);
    assert!(System.installed().iter().all(|p| !p.starts_with(b.lib().activator.dir())));
    let _ = Activator::dir(&b.lib().activator);
}

#[test]
fn a_moved_file_keeps_its_place_and_duplicates_can_be_set_aside() {
    let b = Bench::new("moves");
    let fonts = b.dir.join("fonts");
    let aside = b.dir.join("aside");
    std::fs::create_dir_all(fonts.join("sub")).unwrap();
    std::fs::create_dir_all(&aside).unwrap();
    std::fs::copy(root().join("set/good/TC Fixture One.ttf"), fonts.join("one.ttf")).unwrap();
    std::fs::copy(root().join("set/copies/TC Fixture One copy.ttf"), fonts.join("copy.ttf")).unwrap();
    std::fs::copy(root().join("set/good/TC Fixture Two.otf"), fonts.join("two.otf")).unwrap();
    // `Bench::add` refuses nothing, so the folder may sit beside the database.
    b.add(&fonts);
    let two = b.face("TC Fixture Two Regular");
    std::fs::rename(fonts.join("two.otf"), fonts.join("sub/renamed.otf")).unwrap();
    let folder = b.lib().db.folders().unwrap()[0].id;
    let s = b.rescan(folder);
    assert_eq!((s.read, s.removed), (1, 0));
    assert_eq!(b.face("TC Fixture Two Regular"), two);

    let c = b.lib().checkup().unwrap();
    assert_eq!((c.duplicates.len(), c.duplicates[0].copies.len()), (1, 2));
    let both: Vec<i64> = c.duplicates[0].copies.iter().map(|c| c.file).collect();
    // One copy always stays.
    let r = b.lib().set_aside(&both, &aside).unwrap();
    assert_eq!((r.ids.len(), r.failed.len()), (0, 2));
    let r = b.lib().set_aside(&both[..1], &aside).unwrap();
    assert_eq!((r.ids.len(), r.failed.len()), (1, 0), "{r:?}");
    assert_eq!(std::fs::read_dir(&aside).unwrap().count(), 1);
    assert!(b.lib().move_back(&r.ids).unwrap().is_empty());
    assert!(fonts.join("one.ttf").exists() && fonts.join("copy.ttf").exists());
}
