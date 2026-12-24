// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Makes `src/assets/missing.ttf`: one empty box for every character. It stands behind each
//! preview, so a letter that a font lacks is never quietly shown in some other font.
use typechest_lib::core::sfnt::build;

fn be(v: &[i32]) -> Vec<u8> {
    v.iter().flat_map(|x| (*x as i16).to_be_bytes()).collect()
}

fn main() -> std::io::Result<()> {
    // A box with an inner box cut out, in a 1000-unit square.
    let mut glyph = be(&[2, 60, 0, 540, 700, 3, 7, 0]);
    glyph.extend([1u8; 8]);
    let outer = [(60, 0), (60, 700), (540, 700), (540, 0)];
    let inner = [(100, 40), (500, 40), (500, 660), (100, 660)];
    let points: Vec<(i32, i32)> = outer.into_iter().chain(inner).collect();
    let deltas = |f: fn(&(i32, i32)) -> i32| {
        let mut last = 0;
        points.iter().map(|p| { let d = f(p) - last; last = f(p); d }).collect::<Vec<_>>()
    };
    glyph.extend(be(&deltas(|p| p.0)));
    glyph.extend(be(&deltas(|p| p.1)));
    glyph.resize(glyph.len().next_multiple_of(4), 0);
    let n = glyph.len() as i32;

    // Every character from the first printable one maps to the box. Spaces map to nothing.
    let mut cmap = be(&[0, 1, 3, 10, 0, 12, 13, 0]);
    let groups: &[(u32, u32, u32)] = &[(0x20, 0x20, 2), (0x21, 0x9F, 1), (0xA0, 0xA0, 2), (0xA1, 0x1FFF, 1), (0x2000, 0x200F, 2), (0x2010, 0x2027, 1), (0x2028, 0x202F, 2), (0x2030, 0xFDFF, 1), (0xFE00, 0xFE0F, 2), (0xFE10, 0x10FFFF, 1)];
    for v in [16 + groups.len() as u32 * 12, 0, groups.len() as u32] {
        cmap.extend(v.to_be_bytes());
    }
    for (a, b, g) in groups {
        for v in [a, b, g] {
            cmap.extend(v.to_be_bytes());
        }
    }
    let mut name = be(&[0, 4, 6 + 4 * 12]);
    let label: Vec<u8> = "Missing".encode_utf16().flat_map(u16::to_be_bytes).collect();
    for id in [1, 2, 4, 6] {
        name.extend(be(&[3, 1, 0x409, id, label.len() as i32, 0]));
    }
    name.extend(&label);
    let mut head = be(&[1, 0, 1, 0, 0, 0, 0x5F0F, 0x3CF5, 0, 1000]);
    head.extend([0; 16]);
    head.extend(be(&[60, 0, 540, 700, 0, 8, 2, 0, 0]));
    let mut os2 = be(&[4, 600, 400, 5, 0, 650, 600, 0, 75, 650, 600, 0, 350, 50, 300, 0]);
    os2.extend([0; 10]);
    os2.extend([0; 16]);
    os2.extend(b"NONE");
    os2.extend(be(&[0x40, 0x20, -1, 800, -200, 0, 800, 200]));
    os2.extend([0; 8]);
    os2.extend(be(&[500, 700, 0, 32, 1]));
    let mut post = be(&[3, 0, 0, 0, -75, 50, 0, 0]);
    post.extend([0; 16]);
    let mut maxp = be(&[1, 0, 3, 8, 2, 0, 0, 2]);
    maxp.extend([0; 16]);
    let font = build([0, 1, 0, 0], &[
        (*b"cmap", cmap),
        (*b"glyf", [glyph.clone(), glyph].concat()),
        (*b"head", head),
        (*b"hhea", be(&[1, 0, 800, -200, 0, 600, 60, 60, 540, 1, 0, 0, 0, 0, 0, 0, 0, 3])),
        (*b"hmtx", be(&[600, 60, 600, 60, 300, 0])),
        (*b"loca", be(&[0, n / 2, n, n])),
        (*b"maxp", maxp),
        (*b"name", name),
        (*b"OS/2", os2),
        (*b"post", post),
    ]);
    std::fs::write(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/assets/missing.ttf"), font)
}
