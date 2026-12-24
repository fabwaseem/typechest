// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Real files from other programs. They live in `.fixtures`, so a clean checkout skips them.
use typechest_lib::core::docs;

fn read(name: &str) -> Option<docs::DocFonts> {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.fixtures").join(name);
    let b = std::fs::read(p).ok()?;
    Some(docs::scan(&b).expect(name))
}
fn show(name: &str) {
    let Some(d) = read(name) else { return println!("{name}: not here") };
    println!("{name}: {}", d.kind);
    for n in &d.needs {
        println!(
            "  {} ps={:?} v={} embedded={} letters={} shapes={} | {}",
            n.name, n.ps, n.version, n.embedded, n.letters.len(),
            n.letters.iter().filter(|l| !l.path.is_empty()).count(),
            n.words.chars().take(60).collect::<String>()
        );
    }
}

#[test]
fn real_files() {
    for f in ["adobe/4-pages.idml", "adobe/article-1photo.idml", "adobe/4-pages.indd", "adobe/article-1photo.indd", "adobe/text.psd", "adobe/type-layer.psd", "adobe/pen-text.psd"] {
        show(f);
    }
    for e in std::fs::read_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.fixtures/pdf")).into_iter().flatten().flatten() {
        show(&format!("pdf/{}", e.file_name().to_string_lossy()));
    }
}

/// Damaged on purpose: bytes changed, cut short, or swapped around. Reading may fail, but it
/// must end soon and never bring the program down.
#[test]
fn damaged_client_files() {
    use std::time::{Duration, Instant};
    let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut seeds: Vec<_> = std::fs::read_dir(here.join("resources/sample-job")).unwrap().flatten().map(|f| f.path()).collect();
    for d in ["adobe", "pdf"] {
        let list = std::fs::read_dir(here.join("../.fixtures").join(d)).into_iter().flatten().flatten().map(|f| f.path());
        seeds.extend(list.filter(|p| p.metadata().is_ok_and(|m| m.len() < 120_000)));
    }
    std::panic::set_hook(Box::new(|_| {}));
    // A small fixed generator, so a failure can be repeated.
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    let mut roll = move |n: usize| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % n.max(1) as u64) as usize
    };
    let (mut runs, mut panics, mut slow, mut read) = (0, Vec::new(), Duration::ZERO, 0);
    for p in &seeds {
        let good = std::fs::read(p).unwrap();
        for k in 0..60 {
            let mut b = good.clone();
            match k % 4 {
                0 => b.truncate(roll(good.len())),
                1 => (0..1 + roll(30)).for_each(|_| {
                    let i = roll(b.len());
                    b[i] = roll(256) as u8;
                }),
                2 => {
                    let (i, j) = (roll(b.len()), roll(b.len()));
                    let n = roll(400).min(b.len() - i.max(j));
                    for t in 0..n {
                        b.swap(i + t, j + t);
                    }
                }
                // Numbers made huge, which is where sizes and offsets are read.
                _ => (0..1 + roll(12)).for_each(|_| {
                    let i = roll(b.len());
                    if let Some(d) = (i..b.len()).find(|i| b[*i].is_ascii_digit()) {
                        b[d] = b'9';
                    }
                }),
            }
            let t = Instant::now();
            match std::panic::catch_unwind(|| docs::scan(&b)) {
                Ok(r) => read += usize::from(r.is_ok()),
                Err(_) => panics.push(format!("{} #{k}", p.file_name().unwrap().to_string_lossy())),
            }
            slow = slow.max(t.elapsed());
            runs += 1;
        }
    }
    let _ = std::panic::take_hook();
    println!("{runs} damaged files, {read} still readable, slowest {slow:?}, {} caught panics {panics:?}", panics.len());
    assert!(slow < Duration::from_secs(20), "{slow:?}");
    assert!(panics.is_empty(), "{panics:?}");
}
