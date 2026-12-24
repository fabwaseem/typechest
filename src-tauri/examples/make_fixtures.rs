// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Makes test files from the openly licensed fonts in `.fixtures/fonts` and `resources/sample`.
//!   cargo run --example make_fixtures -- <folder>            small set with damaged files
//!   cargo run --example make_fixtures -- <folder> 20000      a large library
use std::io::Write;
use std::path::Path;
use typechest_lib::core::sfnt::{self, Face};

fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(u16::to_be_bytes).collect()
}

/// The same font under another name, so it counts as a different one.
fn renamed(d: &[u8], family: &str, style: &str, weight: u16, version: &str) -> Vec<u8> {
    let f = Face::open(d, 0).expect("fixture font");
    let ps = format!("{}-{}", family.replace(' ', ""), style.replace(' ', ""));
    let names = [
        (1, family.to_string()),
        (2, style.to_string()),
        (3, format!("{version};{ps}")),
        (4, format!("{family} {style}")),
        (5, format!("Version {version}")),
        (6, ps),
        (13, "This Font Software is licensed under the SIL Open Font License, Version 1.1.".into()),
    ];
    let mut table = Vec::new();
    let mut text = Vec::new();
    for v in [0u16, names.len() as u16, 6 + names.len() as u16 * 12] {
        table.extend(v.to_be_bytes());
    }
    for (id, s) in &names {
        let b = utf16(s);
        for v in [3, 1, 0x409, *id, b.len() as u16, text.len() as u16] {
            table.extend(v.to_be_bytes());
        }
        text.extend(b);
    }
    table.extend(text);
    let tables: Vec<_> = f
        .tables
        .iter()
        .map(|t| {
            let mut b = f.table(&t.tag).unwrap_or_default().to_vec();
            if &t.tag == b"name" {
                b.clone_from(&table);
            }
            if &t.tag == b"OS/2" {
                b[4..6].copy_from_slice(&weight.to_be_bytes());
            }
            (t.tag, b)
        })
        .collect();
    sfnt::build(f.version, &tables)
}

fn woff(d: &[u8]) -> Vec<u8> {
    let f = Face::open(d, 0).expect("fixture font");
    let (mut dir, mut body) = (Vec::new(), Vec::new());
    let start = 44 + f.tables.len() * 20;
    for t in &f.tables {
        let raw = f.table(&t.tag).unwrap_or_default();
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
        z.write_all(raw).expect("memory");
        let mut packed = z.finish().expect("memory");
        if packed.len() >= raw.len() {
            packed = raw.to_vec();
        }
        dir.extend(t.tag);
        for v in [start + body.len(), packed.len(), raw.len(), t.checksum as usize] {
            dir.extend((v as u32).to_be_bytes());
        }
        packed.resize(packed.len().next_multiple_of(4), 0);
        body.extend(packed);
    }
    let sfnt_size = 12 + f.tables.len() * 16 + f.tables.iter().map(|t| t.len.next_multiple_of(4)).sum::<usize>();
    let mut out = Vec::from(*b"wOFF");
    out.extend(f.version);
    out.extend(((start + body.len()) as u32).to_be_bytes());
    out.extend((f.tables.len() as u16).to_be_bytes());
    out.extend([0; 2]);
    out.extend((sfnt_size as u32).to_be_bytes());
    out.extend([0; 24]);
    out.extend(dir);
    out.extend(body);
    out
}

fn main() -> std::io::Result<()> {
    let mut args = std::env::args().skip(1);
    let out = std::path::PathBuf::from(args.next().expect("a folder"));
    let count: usize = args.next().and_then(|n| n.parse().ok()).unwrap_or(0);
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let sample = |p: &str| std::fs::read(root.join("resources/sample").join(p)).expect("run tools/fetch-fonts.mjs first");
    let test = |p: &str| std::fs::read(root.join("../.fixtures/fonts").join(p)).expect("run tools/fetch-fonts.mjs first");
    std::fs::create_dir_all(&out)?;
    if count > 0 {
        let bases = [
            sample("anton/Anton-Regular.ttf"),
            sample("zillaslab/ZillaSlab-Regular.ttf"),
            sample("monoton/Monoton-Regular.ttf"),
            test("librebarcode39/LibreBarcode39-Regular.ttf"),
        ];
        const FIRST: &[&str] = &["Amber", "Basalt", "Cedar", "Dune", "Ember", "Fjord", "Garnet", "Harbor", "Indigo", "Juniper", "Kestrel", "Larch", "Marble", "Nectar", "Onyx", "Poplar", "Quarry", "Rowan", "Sable", "Tundra"];
        const LAST: &[&str] = &["Grotesk", "Serif", "Slab", "Mono", "Text", "Display", "Sans", "Antiqua", "Script", "Gothic"];
        const STYLES: &[(&str, u16)] = &[("Thin", 100), ("Light", 300), ("Regular", 400), ("Medium", 500), ("Bold", 700), ("Black", 900)];
        for i in 0..count {
            let fam = i / STYLES.len();
            let (style, weight) = STYLES[i % STYLES.len()];
            let name = format!("{} {} {}", FIRST[fam % 20], LAST[(fam / 20) % 10], fam / 200 + 1);
            let dir = out.join(format!("{:03}", i / 200));
            std::fs::create_dir_all(&dir)?;
            std::fs::write(dir.join(format!("{}-{style}.ttf", name.replace(' ', ""))), renamed(&bases[fam % bases.len()], &name, style, weight, "1.000"))?;
        }
        return Ok(());
    }
    let put = |name: &str, d: &[u8]| {
        let p = out.join(name);
        std::fs::create_dir_all(p.parent().expect("parent"))?;
        std::fs::write(p, d)
    };
    let anton = sample("anton/Anton-Regular.ttf");
    let zilla = sample("zillaslab/ZillaSlab-Regular.ttf");
    let otf = test("sourceserif/SourceSerif4-Regular.otf");
    let var = test("robotoslab/RobotoSlab[wght].ttf");
    let geist = std::fs::read(root.join("../node_modules/@fontsource-variable/geist/files/geist-latin-wght-normal.woff2"))?;
    // Sound files in every format. All names are Typechest's own, so nothing can be confused
    // with a font that is installed on this PC.
    put("good/TC Fixture One.ttf", &renamed(&anton, "TC Fixture One", "Regular", 400, "1.000"))?;
    put("good/TC Fixture Two.otf", &renamed(&otf, "TC Fixture Two", "Regular", 400, "1.000"))?;
    put("good/TC Fixture Two Bold.otf", &renamed(&test("sourceserif/SourceSerif4-Bold.otf"), "TC Fixture Two", "Bold", 700, "1.000"))?;
    put("good/TC Fixture Var.ttf", &renamed(&var, "TC Fixture Var", "Regular", 400, "1.000"))?;
    put("good/TC Fixture Set.ttc", &sfnt::collection(&[renamed(&zilla, "TC Fixture Set", "Regular", 400, "1.000"), renamed(&sample("zillaslab/ZillaSlab-Bold.ttf"), "TC Fixture Set", "Bold", 700, "1.000")]))?;
    put("good/TC Fixture Web.woff", &woff(&renamed(&zilla, "TC Fixture Web", "Regular", 400, "1.000")))?;
    put("good/Geist web.woff2", &geist)?;
    put("good/TiroDevanagariHindi.ttf", &test("tirodevanagarihindi/TiroDevanagariHindi-Regular.ttf"))?;
    put("copies/TC Fixture One copy.ttf", &renamed(&anton, "TC Fixture One", "Regular", 400, "1.000"))?;
    put("copies/TC Fixture One v2.ttf", &renamed(&anton, "TC Fixture One", "Regular", 400, "2.000"))?;
    // Damaged on purpose.
    put("damaged/empty.ttf", b"")?;
    put("damaged/not a font.ttf", b"<html>Not found</html>")?;
    put("damaged/cut short.ttf", &anton[..anton.len() / 3])?;
    put("damaged/cut short.woff2", &geist[..geist.len() / 2])?;
    put("damaged/header only.otf", b"OTTO\x00\x09")?;
    put("damaged/huge collection.ttc", b"ttcf\x00\x01\x00\x00\xff\xff\xff\xff\x00\x00\x00\x0c")?;
    let edit = |d: &[u8], tag: &[u8; 4], f: &dyn Fn(&mut [u8])| {
        let mut d = d.to_vec();
        let t = *Face::open(&d, 0).expect("font").tables.iter().find(|t| &t.tag == tag).expect("table");
        f(&mut d[t.offset..t.offset + t.len]);
        d
    };
    put("damaged/scrambled index.ttf", &edit(&anton, b"loca", &|t| t.reverse()))?;
    put("damaged/bad widths.ttf", &edit(&anton, b"hhea", &|t| t[34..36].fill(0xff)))?;
    put("damaged/scrambled shapes.otf", &edit(&otf, b"CFF ", &|t| {
        let n = t.len();
        t[n / 2..].iter_mut().enumerate().for_each(|(i, b)| *b = (i * 37 % 256) as u8);
    }))?;
    put("damaged/wrong checksum.ttf", &edit(&renamed(&zilla, "TC Fixture Flawed", "Regular", 400, "1.000"), b"name", &|t| {
        let n = t.len();
        t[n - 1] = b'x';
    }))?;
    Ok(())
}
