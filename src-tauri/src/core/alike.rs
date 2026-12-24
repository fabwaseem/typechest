// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! How close one font comes to another, measured on the letters a document really uses.
//! The document's own letters come from the font subset inside a PDF.
use super::letter::{Line, flat, spans};
use super::shape;
use serde::{Deserialize, Serialize};
use skrifa::GlyphId;
use skrifa::font::Font;
use skrifa::font::glyph::outline::PathElement;

/// Heights at which letters are compared, from below the baseline to above the capitals.
const ROWS: usize = 66;
const LOW: f32 = -0.28;
const HIGH: f32 = 1.04;
/// Strokes this close count as meeting, in ems. Without it, thin letters never agree.
const NEAR: f32 = 0.004;

/// One letter as the document draws it. Lengths are in ems.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Letter {
    pub c: char,
    /// How often the document uses it.
    pub n: u32,
    pub adv: f32,
    /// Outline for the screen, 1000 units to the em, y pointing down. Empty when the PDF
    /// holds only its width.
    pub path: String,
}

pub type Rows = Vec<Vec<(f32, f32)>>;

fn rows(lines: &[Line], scale: f32, shift: f32) -> Rows {
    let moved: Vec<Line> = lines.iter().map(|l| l.map(|(x, y)| (x * scale + shift, y * scale))).collect();
    (0..ROWS)
        .map(|i| spans(&moved, LOW + (HIGH - LOW) * (i as f32 + 0.5) / ROWS as f32))
        .collect()
}

fn length(s: &[(f32, f32)]) -> f32 {
    s.iter().map(|(a, b)| b - a).sum()
}

/// How much of `a` lies on `b` once `b` is grown a little.
fn cover(a: &Rows, b: &Rows) -> (f32, f32) {
    let (mut on, mut all) = (0.0, 0.0);
    for (i, (ra, _)) in a.iter().zip(b).enumerate() {
        all += length(ra);
        let mut near: Vec<(f32, f32)> = b[i].iter().map(|(x, y)| (x - NEAR, y + NEAR)).collect();
        near.sort_by(|p, q| p.0.total_cmp(&q.0));
        let mut merged: Vec<(f32, f32)> = Vec::new();
        for s in near {
            match merged.last_mut() {
                Some(l) if s.0 <= l.1 => l.1 = l.1.max(s.1),
                _ => merged.push(s),
            }
        }
        for (x0, x1) in ra {
            on += merged.iter().map(|(y0, y1)| (x1.min(*y1) - x0.max(*y0)).max(0.0)).sum::<f32>();
        }
    }
    (on, all)
}

fn agree(a: &Rows, b: &Rows) -> Option<f32> {
    let ((x, ax), (y, by)) = (cover(a, b), cover(b, a));
    (ax + by > 0.0).then(|| (x + y) / (ax + by))
}

fn top(l: &[Line]) -> f32 {
    l.iter().flatten().map(|p| p.1).fold(f32::MIN, f32::max)
}
fn middle(l: &[Line]) -> f32 {
    let x = l.iter().flatten().map(|p| p.0);
    let (a, b) = x.fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(x), b.max(x)));
    (a + b) / 2.0
}

/// Reads the path written by `svg` back into straight pieces.
fn parse(path: &str) -> Vec<Line> {
    let mut out = Vec::new();
    let mut nums = Vec::new();
    let mut cmd = ' ';
    let mut el = Vec::new();
    let mut word = String::new();
    let mut flush = |cmd: char, n: &mut Vec<f32>| {
        let at = |i: usize| n[i] / 1000.0;
        match (cmd, n.len()) {
            ('M', 2) => el.push(PathElement::MoveTo { x: at(0), y: -at(1) }),
            ('L', 2) => el.push(PathElement::LineTo { x: at(0), y: -at(1) }),
            ('Q', 4) => el.push(PathElement::QuadTo { cx0: at(0), cy0: -at(1), x: at(2), y: -at(3) }),
            ('C', 6) => el.push(PathElement::CurveTo {
                cx0: at(0), cy0: -at(1), cx1: at(2), cy1: -at(3), x: at(4), y: -at(5),
            }),
            ('Z', _) => el.push(PathElement::Close),
            _ => {}
        }
        n.clear();
    };
    for c in path.chars().chain(['Z']) {
        if c.is_ascii_uppercase() || c == ' ' {
            if let Ok(v) = word.parse::<f32>() {
                nums.push(v);
            }
            word.clear();
            if c != ' ' {
                flush(cmd, &mut nums);
                cmd = c;
            }
        } else {
            word.push(c);
        }
    }
    out.extend(flat(el));
    out
}

pub fn svg(outline: &[PathElement], scale: f32) -> String {
    use std::fmt::Write;
    let k = scale * 1000.0;
    let mut s = String::new();
    for e in outline {
        let _ = match *e {
            PathElement::MoveTo { x, y } => write!(s, "M{:.0} {:.0}", x * k, -y * k),
            PathElement::LineTo { x, y } => write!(s, "L{:.0} {:.0}", x * k, -y * k),
            PathElement::QuadTo { cx0, cy0, x, y } => {
                write!(s, "Q{:.0} {:.0} {:.0} {:.0}", cx0 * k, -cy0 * k, x * k, -y * k)
            }
            PathElement::CurveTo { cx0, cy0, cx1, cy1, x, y } => write!(
                s,
                "C{:.0} {:.0} {:.0} {:.0} {:.0} {:.0}",
                cx0 * k, -cy0 * k, cx1 * k, -cy1 * k, x * k, -y * k
            ),
            PathElement::Close => write!(s, "Z"),
        };
        if s.len() > 60_000 {
            return String::new();
        }
    }
    s
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Alike {
    /// 0 to 100. Missing when the document holds no letter shapes.
    pub shape: Option<f32>,
    /// How much longer the same text runs, in percent. Negative is shorter.
    pub longer: Option<f32>,
    /// Every letter is as wide as in the document, so no line breaks anywhere else.
    #[serde(default)]
    pub same_widths: bool,
    /// The size, in percent, at which the text keeps its length.
    pub size: Option<f32>,
    /// Letters the document uses and this font lacks.
    pub lacks: String,
    /// The weight that comes closest, for a variable font.
    pub wght: Option<f32>,
}

struct Target {
    letter: Letter,
    lines: Vec<Line>,
}

fn measure(font: &Font, target: &[Target]) -> Alike {
    let upem = f32::from(font.metrics().units_per_em).max(16.0);
    let (map, metrics) = (font.charmap(), font.glyph_metrics());
    let (mut was, mut now, mut drift) = (0.0, 0.0, 0.0);
    let mut lacks = String::new();
    let mut pairs = Vec::new();
    for t in target {
        let l = &t.letter;
        let Some(g) = map.map_unicode(l.c as u32).filter(|g| g.to_u32() != 0) else {
            lacks.push(l.c);
            continue;
        };
        let adv = metrics.h_advance(GlyphId::new(g.to_u32())) / upem;
        was += l.adv * l.n as f32;
        now += adv * l.n as f32;
        drift += (adv - l.adv).abs() * l.n as f32;
        if !t.lines.is_empty() {
            let own: Vec<Line> = flat(shape::outline(font, g.to_u32()))
                .into_iter()
                .map(|l| l.map(|(x, y)| (x / upem, y / upem)))
                .collect();
            if !own.is_empty() {
                pairs.push((t, own));
            }
        }
    }
    // Letters are compared at the same height, because a designer would set them that way.
    let heights: Vec<f32> = pairs
        .iter()
        .filter(|(t, own)| t.letter.c.is_alphabetic() && top(own) > 0.05)
        .map(|(t, own)| top(&t.lines) / top(own))
        .collect();
    let scale = if heights.is_empty() { 1.0 } else { heights.iter().sum::<f32>() / heights.len() as f32 };
    let scale = scale.clamp(0.7, 1.4);
    let (mut sum, mut weight) = (0.0, 0.0);
    for (t, own) in &pairs {
        let shift = middle(&t.lines) - middle(own) * scale;
        if let Some(a) = agree(&rows(&t.lines, 1.0, 0.0), &rows(own, scale, shift)) {
            // Common letters matter more, but rare ones still show.
            let w = (t.letter.n as f32).sqrt();
            sum += a * w;
            weight += w;
        }
    }
    Alike {
        shape: (weight > 0.0).then(|| (sum / weight * 1000.0).round() / 10.0),
        longer: (was > 0.0 && now > 0.0).then(|| ((now / was - 1.0) * 1000.0).round() / 10.0),
        size: (was > 0.0 && now > 0.0).then(|| (was / now * 1000.0).round() / 10.0),
        same_widths: was > 0.0 && lacks.is_empty() && drift / was < 0.004,
        lacks,
        wght: None,
    }
}

pub fn compare(font: &Font, letters: &[Letter]) -> Alike {
    let target: Vec<Target> =
        letters.iter().take(160).map(|l| Target { letter: l.clone(), lines: parse(&l.path) }).collect();
    let axis = font.axes().iter().find(|a| a.tag() == "wght").map(|a| (a.min_value(), a.max_value()));
    let Some((lo, hi)) = axis.filter(|(a, b)| a < b) else { return measure(font, &target) };
    // Few letters are enough to find the weight. The full set then measures it.
    let mut quick: Vec<&Target> = target.iter().filter(|t| !t.lines.is_empty()).collect();
    quick.sort_by_key(|t| std::cmp::Reverse(t.letter.n));
    let quick: Vec<Target> =
        quick.into_iter().take(8).map(|t| Target { letter: t.letter.clone(), lines: t.lines.clone() }).collect();
    let at = |w: f32| shape::variation(font, &[("wght".into(), w)]);
    let best = (1..=9)
        .map(|i| i as f32 * 100.0)
        .filter(|w| (lo..=hi).contains(w))
        .map(|w| (w, measure(&at(w), &quick).shape.unwrap_or(0.0)))
        .max_by(|a, b| a.1.total_cmp(&b.1).then_with(|| (b.0 - 400.0).abs().total_cmp(&(a.0 - 400.0).abs())))
        .map_or(400f32.clamp(lo, hi), |b| b.0);
    Alike { wght: Some(best), ..measure(&at(best), &target) }
}

pub const PRINT: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

/// Widths of the basic letters, then the heights of x and H and the stem of H, in
/// thousandths of an em. Small enough to keep for every font in a library.
pub fn print(font: &Font) -> Vec<u16> {
    let upem = f32::from(font.metrics().units_per_em).max(16.0);
    let (map, metrics) = (font.charmap(), font.glyph_metrics());
    let unit = |v: f32| (v / upem * 1000.0).round().clamp(0.0, 9999.0) as u16;
    let glyph = |c: char| map.map_unicode(c as u32).map(|g| g.to_u32()).filter(|g| *g != 0);
    let mut out: Vec<u16> =
        PRINT.chars().map(|c| glyph(c).map_or(0, |g| unit(metrics.h_advance(GlyphId::new(g))))).collect();
    let shape = |c| glyph(c).map(|g| flat(shape::outline(font, g))).filter(|l| !l.is_empty());
    out.push(shape('x').map_or(0, |l| unit(top(&l))));
    let h = shape('H');
    out.push(h.as_ref().map_or(0, |l| unit(top(l))));
    out.push(h.map_or(0, |l| spans(&l, top(&l) * 0.28).first().map_or(0, |s| unit(s.1 - s.0))));
    out
}

/// A quick distance between a document's letters and a stored print. Smaller is closer.
pub fn far(letters: &[Letter], print: &[u16]) -> Option<f32> {
    let (mut sum, mut n, mut was, mut now) = (0.0, 0.0, 0.0, 0.0);
    let pairs: Vec<(f32, f32, f32)> = letters
        .iter()
        .filter_map(|l| {
            let at = PRINT.find(l.c)?;
            let own = f32::from(*print.get(at)?);
            (own > 0.0 && l.adv > 0.0).then(|| (l.adv * 1000.0, own, (l.n as f32).sqrt()))
        })
        .collect();
    for (a, b, w) in &pairs {
        was += a * w;
        now += b * w;
    }
    // Overall size is easy to correct, so mostly the rhythm of the widths counts.
    let k = was / f32::max(now, 1.0);
    for (a, b, w) in &pairs {
        sum += (a - b * k).abs() * w;
        n += w;
    }
    (pairs.len() >= 5).then(|| sum / n + (k - 1.0).abs() * 60.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::meta;

    fn font(p: &str) -> Font {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/sample");
        meta::open(&std::sync::Arc::new(std::fs::read(root.join(p)).expect(p)), 0).expect("opens")
    }
    fn letters(f: &Font) -> Vec<Letter> {
        let upem = f32::from(f.metrics().units_per_em);
        "Hamburgefonstiv"
            .chars()
            .map(|c| {
                let g = f.charmap().map_unicode(c as u32).expect("glyph");
                Letter {
                    c,
                    n: 3,
                    adv: f.glyph_metrics().h_advance(g) / upem,
                    path: svg(&shape::outline(f, g.to_u32()), 1.0 / upem),
                }
            })
            .collect()
    }

    #[test]
    fn a_font_is_identical_to_itself_and_kin_beat_strangers() {
        let poppins = font("poppins/Poppins-Regular.ttf");
        let l = letters(&poppins);
        let own = compare(&poppins, &l);
        assert!(own.shape.unwrap() > 99.5, "{own:?}");
        assert!(own.longer == Some(0.0) && own.same_widths);
        let of = |p: &str| compare(&font(p), &l).shape.unwrap();
        let (kin, slab, black) =
            (of("poppins/Poppins-Medium.ttf"), of("zillaslab/ZillaSlab-Regular.ttf"), of("anton/Anton-Regular.ttf"));
        assert!(kin > slab && slab > black, "{kin} {slab} {black}");
        assert!(far(&l, &print(&poppins)).unwrap() < 1.0);
        assert!(far(&l, &print(&font("anton/Anton-Regular.ttf"))).unwrap() > 20.0);
    }

    #[test]
    fn a_variable_font_finds_its_weight() {
        let work = font("worksans/WorkSans[wght].ttf");
        let bold = shape::variation(&work, &[("wght".into(), 700.0)]);
        let found = compare(&work, &letters(&bold));
        assert_eq!(found.wght, Some(700.0), "{found:?}");
        assert!(found.shape.unwrap() > 99.0);
    }

    #[test]
    fn missing_letters_are_named() {
        let mut l = letters(&font("poppins/Poppins-Regular.ttf"));
        l.push(Letter { c: '漢', n: 1, adv: 1.0, path: String::new() });
        assert_eq!(compare(&font("anton/Anton-Regular.ttf"), &l).lacks, "漢");
    }
}
