// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Tells serif, slab and sans apart by measuring the capital H, for the many fonts that
//! leave their own description empty.
use super::classify::Class;
use skrifa::font::Font;
use skrifa::font::glyph::outline::PathElement;

pub type Line = [(f32, f32); 2];

fn lines(font: &Font, c: char) -> Vec<Line> {
    let Some(g) = font.charmap().map_unicode(c as u32).map(|g| g.to_u32()).filter(|g| *g != 0) else {
        return vec![];
    };
    flat(super::shape::outline(font, g))
}

/// Curves as short straight pieces.
pub fn flat(outline: Vec<PathElement>) -> Vec<Line> {
    let mut out = Vec::new();
    let (mut from, mut start) = ((0.0, 0.0), (0.0, 0.0));
    for e in outline {
        let curve: Vec<(f32, f32)> = match e {
            PathElement::MoveTo { x, y } => {
                (from, start) = ((x, y), (x, y));
                continue;
            }
            PathElement::LineTo { x, y } => vec![(x, y)],
            PathElement::QuadTo { cx0, cy0, x, y } => (1..=8)
                .map(|i| {
                    let t = i as f32 / 8.0;
                    let u = 1.0 - t;
                    let at = |a: f32, b: f32, c: f32| u * u * a + 2.0 * u * t * b + t * t * c;
                    (at(from.0, cx0, x), at(from.1, cy0, y))
                })
                .collect(),
            PathElement::CurveTo { cx0, cy0, cx1, cy1, x, y } => (1..=8)
                .map(|i| {
                    let t = i as f32 / 8.0;
                    let u = 1.0 - t;
                    let at = |a: f32, b: f32, c: f32, d: f32| {
                        u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d
                    };
                    (at(from.0, cx0, cx1, x), at(from.1, cy0, cy1, y))
                })
                .collect(),
            PathElement::Close => vec![start],
        };
        for p in curve {
            out.push([from, p]);
            from = p;
        }
        if out.len() > 20_000 {
            return vec![];
        }
    }
    out
}

/// The inked stretches of a letter at one height.
pub fn spans(lines: &[Line], y: f32) -> Vec<(f32, f32)> {
    let mut cuts: Vec<(f32, i32)> = lines
        .iter()
        .filter(|[a, b]| (a.1 <= y) != (b.1 <= y))
        .map(|[a, b]| (a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0), if b.1 > a.1 { 1 } else { -1 }))
        .collect();
    cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut out, mut wind, mut open) = (Vec::new(), 0, 0.0);
    for (x, w) in cuts {
        if wind == 0 {
            open = x;
        }
        wind += w;
        if wind == 0 && x > open {
            out.push((open, x));
        }
    }
    out
}

pub fn class(font: &Font) -> Option<Class> {
    let h = lines(font, 'H');
    let top = h.iter().flatten().map(|p| p.1).fold(f32::MIN, f32::max);
    let bottom = h.iter().flatten().map(|p| p.1).fold(f32::MAX, f32::min);
    let cap = top - bottom;
    if h.is_empty() || !cap.is_finite() || cap <= 0.0 {
        return None;
    }
    let row = |t: f32| spans(&h, bottom + cap * t);
    let ink = |t: f32| row(t).iter().map(|s| s.1 - s.0).sum::<f32>();
    // An H has two stems, upright or slanted, above and below its bar. Anything else is
    // handwriting or decoration and stays unsorted.
    let stems: Vec<_> = [0.25, 0.32, 0.7, 0.77].map(row).into();
    if stems.iter().any(|s| s.len() != 2) {
        return None;
    }
    let widths: Vec<f32> = stems.iter().flatten().map(|s| s.1 - s.0).collect();
    let stem = widths.iter().sum::<f32>() / widths.len() as f32;
    let even = widths.iter().all(|w| (w / stem - 1.0).abs() < 0.12);
    // Both stems must lean the same way by the same amount.
    let lean = |i: usize| stems[2][i].0 - stems[0][i].0;
    if !even || stem <= 0.0 || (lean(0) - lean(1)).abs() > cap * 0.02 {
        return None;
    }
    let foot = ink(0.012).max(ink(0.02));
    if foot < stem * 2.0 * 1.3 {
        return Some(Class::Sans);
    }
    // How far up the serif keeps at least half its extra width.
    let edge = stem * 2.0 + (foot - stem * 2.0) * 0.5;
    let thick = (1..60).map(|i| i as f32 * 0.004).take_while(|t| ink(*t) > edge).last().unwrap_or(0.0) * cap;
    Some(if thick > stem * 0.62 { Class::Slab } else { Class::Serif })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sorts_the_sample_fonts() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/sample");
        let mut got = Vec::new();
        for (folder, want) in [
            ("amiri", Some(Class::Serif)),
            ("cormorantgaramond", Some(Class::Serif)),
            ("fraunces", Some(Class::Serif)),
            ("poppins", Some(Class::Sans)),
            ("rubik", Some(Class::Sans)),
            ("spacegrotesk", Some(Class::Sans)),
            ("worksans", Some(Class::Sans)),
            ("zillaslab", Some(Class::Slab)),
            ("monoton", None),
        ] {
            for f in std::fs::read_dir(root.join(folder)).expect(folder) {
                let p = f.expect("entry").path();
                if p.extension().is_some_and(|e| e == "ttf" || e == "otf") {
                    let data: super::super::meta::Bytes = std::sync::Arc::new(std::fs::read(&p).expect("font"));
                    let found = class(&super::super::meta::open(&data, 0).expect("opens"));
                    if found != want {
                        got.push(format!("{}: {found:?}, not {want:?}", p.display()));
                    }
                }
            }
        }
        assert!(got.is_empty(), "{got:#?}");
    }
}
