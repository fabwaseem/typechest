// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! A client job from the first file to the handover, with the real helper processes. Windows
//! itself is replaced by a stand-in, so nothing is turned on for real.
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use typechest_lib::core::docs;
use typechest_lib::core::filter::Origin;
use typechest_lib::core::rights::{Use, Verdict};
use typechest_lib::platform::FontSystem;
use typechest_lib::service::jobs::Status;
use typechest_lib::service::library::Library;

#[derive(Default)]
struct Pretend(Mutex<Vec<PathBuf>>, Mutex<Vec<PathBuf>>);
impl FontSystem for Pretend {
    fn load(&self, f: &Path) -> Result<(), String> {
        self.0.lock().unwrap().push(f.into());
        Ok(())
    }
    fn unload(&self, f: &Path) -> bool {
        self.0.lock().unwrap().retain(|x| x != f);
        true
    }
    fn remember(&self, _: &str, f: &Path) -> Result<(), String> {
        self.1.lock().unwrap().push(f.into());
        Ok(())
    }
    fn forget(&self, f: &Path) -> Result<(), String> {
        self.1.lock().unwrap().retain(|x| x != f);
        Ok(())
    }
    fn remembered(&self, f: &Path) -> bool {
        self.1.lock().unwrap().contains(&f.into())
    }
    fn announce(&self) {}
    fn session(&self) -> String {
        "test".into()
    }
    fn installed(&self) -> Vec<PathBuf> {
        vec![]
    }
}

fn bench(name: &str) -> (PathBuf, Arc<Pretend>, Library) {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = here.join("../.fixtures/test-runs").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("out")).unwrap();
    let sys = Arc::new(Pretend::default());
    let lib = Library::open(dir.join("data"), env!("CARGO_BIN_EXE_typechest").into(), sys.clone()).unwrap();
    let folder = here.join("resources/sample");
    let id = lib.db.add_folder(&folder.to_string_lossy(), Origin::Folder).unwrap();
    let f = lib.db.folders().unwrap().into_iter().find(|f| f.id == id).unwrap();
    lib.scan(&f, &|_| {}).unwrap();
    (dir, sys, lib)
}
fn sample(n: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/sample-job").join(n)
}

#[test]
fn from_a_client_file_to_a_handover() {
    let (dir, sys, lib) = bench("job");
    let id = lib.new_job("Harbour Lights", false).unwrap();
    // The Word file alone names a missing font and shows nothing of it.
    lib.job_files(id, &[sample("Programme.docx")]).unwrap();
    let v = lib.view_job(id).unwrap();
    assert_eq!(v.asks.iter().map(|a| (a.name.as_str(), a.status)).collect::<Vec<_>>(), [
        ("Cormorant Garamond", Status::Library),
        ("DM Sans", Status::Missing)
    ]);
    // The proof adds the letters.
    let t = Instant::now();
    lib.job_files(id, &[sample("Programme proof.pdf")]).unwrap();
    println!("matched in {} ms", t.elapsed().as_millis());
    let v = lib.view_job(id).unwrap();
    for a in &v.asks {
        println!("{} {:?} letters={} shapes={} words={:?}\n   check={:?}", a.name, a.status, a.letters, a.shapes, a.words, a.check.as_ref().map(|c| (&c.label, &c.alike)));
        for o in lib.job_detail(id, &a.key).unwrap().offers {
            println!("   {} {:?} {}", o.label, o.alike, o.why);
        }
    }
    let same = v.asks.iter().find(|a| a.key == "cormorantgaramond").unwrap().check.as_ref().unwrap();
    assert!(same.alike.shape.unwrap() > 98.0 && same.alike.longer.unwrap().abs() < 0.2, "{same:?}");
    let dm = v.asks.iter().find(|a| a.key == "dmsans").unwrap();
    let offer = dm.offer.clone().unwrap();
    assert!(offer.label.starts_with("Rubik"), "{offer:?}");

    lib.job_swap(id, "dmsans", offer.face, None).unwrap();
    let bold = v.asks.iter().find(|a| a.key == "dmsans bold").unwrap().offer.clone().unwrap();
    lib.job_swap(id, "dmsans bold", bold.face, None).unwrap();
    let on = lib.job_ready(id).unwrap();
    assert!(on.refused.is_empty() && on.clashes.is_empty() && on.changed.len() >= 2, "{on:?}");
    assert_eq!(sys.0.lock().unwrap().len(), on.changed.len());

    let mut j = lib.job(id).unwrap();
    j.data.uses = [Use::Pdf, Use::Send].into();
    lib.put_job(&j).unwrap();
    let v = lib.view_job(id).unwrap();
    assert!(v.asks.iter().all(|a| a.rulings.iter().all(|r| r.verdict == Verdict::Yes)));
    let h = lib.job_handover(id, &dir.join("out"), true).unwrap();
    let to = PathBuf::from(&h.folder);
    assert!(to.join("Font report.pdf").metadata().unwrap().len() > 5000);
    assert!(std::fs::read_to_string(to.join("Fonts.csv")).unwrap().contains("Rubik"));
    assert!(to.join("Fonts/Rubik/OFL.txt").exists() && h.kept == 0 && h.sent == 3, "{h:?}");
    let copy = std::fs::read(to.join("Documents with stand-ins/Programme.docx")).unwrap();
    let names: Vec<String> = docs::scan(&copy).unwrap().needs.into_iter().map(|n| n.name).collect();
    assert_eq!(names, ["Cormorant Garamond", "Rubik"]);
    assert_eq!(docs::scan(&std::fs::read(sample("Programme.docx")).unwrap()).unwrap().needs[1].name, "DM Sans");
    assert!(lib.new_job("Second", false).is_ok() && lib.new_job("Third", false).is_ok());
    assert!(lib.new_job("Sample", true).is_ok());

    lib.job_away(id).unwrap();
    assert!(sys.0.lock().unwrap().is_empty() && sys.1.lock().unwrap().is_empty());
}

#[test]
fn a_font_two_jobs_share_stays_until_both_are_put_away() {
    let (_, sys, lib) = bench("job-share");
    let make = |name: &str, sample_job| {
        let id = lib.new_job(name, sample_job).unwrap();
        lib.job_files(id, &[sample("Programme.docx")]).unwrap();
        id
    };
    let (a, b) = (make("A", false), make("B", true));
    lib.job_ready(a).unwrap();
    let n = sys.0.lock().unwrap().len();
    assert!(n > 0);
    lib.job_ready(b).unwrap();
    lib.job_away(a).unwrap();
    assert_eq!(sys.0.lock().unwrap().len(), n);
    lib.job_away(b).unwrap();
    assert!(sys.0.lock().unwrap().is_empty());
}

/// Known answers. Five fonts of Windows have a twin drawn to the same widths, which must come
/// first among more than 40 families by its letters alone. Courier New has two: Cousine only
/// shares the widths, Courier Prime also shares the design. Cambria is left out, because the
/// published Caladea does not have its widths, whatever is often said.
#[cfg(windows)]
#[test]
fn finds_the_known_twin() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let set = here.join("../.fixtures/match");
    let windows = PathBuf::from(std::env::var_os("WINDIR").unwrap()).join("Fonts");
    if !set.exists() || !windows.join("georgia.ttf").exists() {
        return println!("skipped: the comparison fonts are not here");
    }
    let (_, _, lib) = bench("job-twins");
    let id = lib.db.add_folder(&set.to_string_lossy(), Origin::Folder).unwrap();
    let f = lib.db.folders().unwrap().into_iter().find(|f| f.id == id).unwrap();
    lib.scan(&f, &|_| {}).unwrap();
    let mut wrong = vec![];
    for (file, index, twin) in [
        ("arial.ttf", 0, "Arimo"),
        ("times.ttf", 0, "Tinos"),
        ("cour.ttf", 0, "Courier Prime"),
        ("calibri.ttf", 0, "Carlito"),
        ("georgia.ttf", 0, "Gelasio"),
    ] {
        let need = drawn(&windows.join(file), index);
        let t = Instant::now();
        let got = lib.offers(&need).unwrap();
        println!("{file} in {} ms", t.elapsed().as_millis());
        for g in got.iter().take(3) {
            println!("   {} {:?} {:?} {}", g.label, g.alike.shape, g.alike.longer, g.alike.same_widths);
        }
        if !got[0].label.starts_with(twin) {
            wrong.push(format!("{file}: {}", got[0].label));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// What a proof would show of a font, under a name that gives nothing away.
#[cfg(windows)]
fn drawn(path: &Path, index: u32) -> docs::Need {
    use typechest_lib::core::{alike, meta, shape};
    let f = meta::open(&Arc::new(std::fs::read(path).unwrap()), index).unwrap();
    let upem = f32::from(f.metrics().units_per_em);
    let mut need = docs::Need::new("Unknown Client Font");
    let text = "The quick brown fox jumps over 13 lazy dogs while Harbour Lights shine by the Quay";
    for c in text.chars().filter(|c| *c != ' ') {
        if let Some(l) = need.letters.iter_mut().find(|l| l.c == c) {
            l.n += 1;
            continue;
        }
        let g = f.charmap().map_unicode(c as u32).unwrap();
        let path = alike::svg(&shape::outline(&f, g.to_u32()), 1.0 / upem);
        need.letters.push(alike::Letter { c, n: 1, adv: f.glyph_metrics().h_advance(g) / upem, path });
    }
    need
}

#[test]
fn stop_keeps_what_was_read() {
    let (dir, _, lib) = bench("halt");
    let id = lib.new_job("Long", false).unwrap();
    let many: Vec<PathBuf> = (0..60)
        .map(|i| {
            let to = dir.join(format!("{i}.pdf"));
            std::fs::copy(sample("Programme proof.pdf"), &to).unwrap();
            to
        })
        .collect();
    let (read, took) = std::thread::scope(|s| {
        s.spawn(|| {
            std::thread::sleep(std::time::Duration::from_millis(400));
            lib.halt.store(true, std::sync::atomic::Ordering::Relaxed);
        });
        let t = Instant::now();
        (lib.job_files(id, &many).unwrap(), t.elapsed())
    });
    println!("stopped after {read} files, {took:?}");
    let v = lib.view_job(id).unwrap();
    assert!((1..60).contains(&read) && v.files.len() == read);
    assert!(v.asks.iter().any(|a| a.status == Status::Missing && !a.compared));
    // Looking again finds the stand-ins that were left out.
    lib.job_match(id, None).unwrap();
    assert!(lib.view_job(id).unwrap().asks.iter().all(|a| a.status != Status::Missing || a.compared));
}

/// Writes the report's first page as a picture, to look at.
#[test]
fn the_report_can_be_drawn() {
    use typechest_lib::core::specimen::{Output, Report, ReportRow, Spec, SpecFace, Template, make};
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let face = |p: &str, family: &str| SpecFace {
        path: here.join("resources/sample").join(p).to_string_lossy().into_owned(),
        index: 0,
        family: family.into(),
        style: "Regular".into(),
        note: String::new(),
        axes: vec![("wght".into(), 400.0)],
        features: vec![],
        sample: None,
    };
    let row = |name: &str, used: &str, face, verdict: &str| ReportRow {
        name: name.into(),
        used: used.into(),
        face,
        words: "Three days of music on the water".into(),
        licence: "Open Font License".into(),
        rulings: vec![("Print or PDF".into(), verdict.into(), "The Open Font License allows this.".into())],
    };
    let spec = Spec {
        template: Template::Report,
        faces: vec![face("cormorantgaramond/CormorantGaramond[wght].ttf", "Cormorant"), face("rubik/Rubik[wght].ttf", "Rubik")],
        text: String::new(),
        paper: "a4".into(),
        ink: "#16181d".into(),
        ground: "#ffffff".into(),
        pairing: None,
        report: Some(Report {
            title: "Harbour Lights festival".into(),
            client: "Harbour Lights".into(),
            date: "2026-12-24".into(),
            files: vec!["Programme.docx".into(), "Programme proof.pdf".into()],
            rows: vec![
                row("Cormorant Garamond", "Cormorant Garamond Variable, version 4.001.", Some(0), "Allowed"),
                row("DM Sans", "Stand-in: Rubik Variable at weight 400. Text runs 1.8% longer.", Some(1), "Allowed"),
                ReportRow { name: "Halcyon Grotesque".into(), used: "Missing. No font was chosen in its place.".into(), ..ReportRow::default() },
                row("Example Shop Sans Condensed Extra Bold", "Example Shop Sans, version 1.", Some(1), "Not allowed"),
            ],
        }),
    };
    let made = make(&spec, &Output::Png { page: 0, dpi: 110.0 }).unwrap();
    assert_eq!(made.pages, 1);
    let out = here.join("../.fixtures/test-runs");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("report.png"), made.bytes).unwrap();
}
