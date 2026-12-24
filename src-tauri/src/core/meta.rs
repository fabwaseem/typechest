// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! What Typechest remembers about a font, and the fuller sheet shown in the inspector.
use super::classify::{self, Class, Embedding, Hints, Licence};
use super::langs;
use super::sfnt::{self, Face, Format, Problem, Severity, u16_at};
use serde::{Deserialize, Serialize};
use skrifa::font::attribute::Style;
use skrifa::font::Font;
use skrifa::font::glyph::outline::NullSink;
use skrifa::raw::types::NameId;
use skrifa::{DrawMemory, GlyphId, ScalerFont};
use std::collections::HashSet;

/// Raise this when the reader learns something new, so unchanged files are read again.
pub const READER_VERSION: i64 = 4;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Axis {
    pub tag: String,
    pub name: String,
    pub min: f32,
    pub default: f32,
    pub max: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FaceMeta {
    pub index: u32,
    pub family: String,
    pub style: String,
    pub full_name: String,
    pub ps_name: String,
    /// The family name older apps and Office use, such as “Inter SemiBold”.
    pub gdi_family: String,
    pub version: String,
    pub weight: u16,
    /// Percent of normal width.
    pub width: f32,
    pub italic: bool,
    pub class: Class,
    pub foundry: String,
    pub designer: String,
    pub licence: Licence,
    pub embedding: Embedding,
    pub glyphs: u32,
    pub axes: Vec<Axis>,
    /// Space separated, sorted.
    pub features: String,
    /// Hexadecimal bit set, in the order of `langs::LANGUAGES`.
    pub langs: String,
    /// Set when the font has no Latin letters.
    pub sample: Option<String>,
    pub problems: Vec<Problem>,
    /// Letter widths and heights for finding stand-ins. See `alike::print`.
    #[serde(default)]
    pub print: Vec<u16>,
}

impl FaceMeta {
    pub fn damaged(&self) -> bool {
        self.problems.iter().any(|p| p.severity == Severity::Damaged)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileMeta {
    pub hash: String,
    pub format: Option<Format>,
    pub faces: Vec<FaceMeta>,
    /// Why nothing in the file can be used.
    pub problem: Option<String>,
}

fn clean(s: String) -> String {
    // Names from damaged files can hold control characters or be enormous.
    s.chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .take(6000)
        .collect::<String>()
        .trim()
        .to_string()
}

pub fn name(f: &Font, id: u16) -> Option<String> {
    f.names()
        .get(NameId::new(id))
        .and_then(|n| n.english_or_first())
        .map(|n| clean(n.name().chars().collect()))
        .filter(|s| !s.is_empty())
}

fn line(s: String) -> String {
    s.replace('\n', " ").chars().take(200).collect()
}

/// Reads a whole file. Problems are reported inside the result, never as a panic.
pub fn read_file(bytes: Vec<u8>, stem: &str) -> FileMeta {
    let hash = blake3::hash(&bytes).to_hex().to_string();
    let format = sfnt::sniff(&bytes);
    let bad = |problem: String| FileMeta {
        hash: hash.clone(),
        format,
        faces: vec![],
        problem: Some(problem),
    };
    let data = match sfnt::unpack(bytes) {
        Ok((_, d)) => d,
        Err(e) => return bad(e),
    };
    let count = match sfnt::directories(&data) {
        Ok(d) => d.len() as u32,
        Err(e) => return bad(e),
    };
    let shared: Bytes = std::sync::Arc::new(data);
    let mut faces = Vec::new();
    let mut first_error = None;
    for i in 0..count {
        match read_face(&shared, i, stem) {
            Ok(f) => faces.push(f),
            Err(e) => first_error = first_error.or(Some(e)),
        }
    }
    if faces.is_empty() {
        return bad(first_error.unwrap_or_else(|| "The file holds no fonts.".into()));
    }
    let mut out = bad(String::new());
    out.problem = first_error.map(|e| format!("Part of the collection cannot be read. {e}"));
    out.faces = faces;
    out
}

pub type Bytes = std::sync::Arc<Vec<u8>>;

pub fn open(data: &Bytes, index: u32) -> Result<Font, String> {
    let shared: std::sync::Arc<dyn AsRef<[u8]> + Send + Sync> = data.clone();
    Font::new(shared, index).ok_or_else(|| "The font's tables cannot be read.".into())
}

fn read_face(data: &Bytes, index: u32, stem: &str) -> Result<FaceMeta, String> {
    let raw = Face::open(data, index)?;
    let font = open(data, index)?;
    let mut problems = sfnt::check(&raw);

    let map = font.charmap();
    let cover: HashSet<u32> = map.unicodes().take(200_000).map(|(c, _)| c).collect();
    if cover.is_empty() {
        problems.push(Problem::flawed(
            "No characters are mapped to letters, so typing with this font shows nothing.",
        ));
    }
    if !problems.iter().any(|p| p.severity == Severity::Damaged) {
        problems.extend(draw_test(&font));
    }

    // Found by experiment: Windows refuses to load a font without these four, unless it is
    // variable. Web fonts are often stripped of them.
    if font.axes().is_empty() && (1..=4).any(|id| name(&font, id).is_none()) {
        problems.push(Problem::flawed(
            "Some of the font's names are missing, so it cannot be turned on.",
        ));
    }
    let family = name(&font, 16).or_else(|| name(&font, 1));
    if family.is_none() {
        problems.push(Problem::flawed("The font has no family name. The file name is shown instead."));
    }
    let family = line(family.unwrap_or_else(|| stem.to_string()));
    let style = line(name(&font, 17).or_else(|| name(&font, 2)).unwrap_or_else(|| "Regular".into()));
    let attrs = font.default_attributes();
    let os2 = raw.table(b"OS/2").unwrap_or(&[]);
    let copyright = name(&font, 0).unwrap_or_default();
    let vendor = os2.get(58..62).map(sfnt::tag_text).unwrap_or_default();
    let bits = langs::supported(&cover);
    let latin = ('a'..='z').all(|c| cover.contains(&(c as u32)));
    let sample = if latin {
        None
    } else {
        langs::native_sample(bits).map(str::to_string).or_else(|| {
            let s: String = map
                .unicodes()
                .filter(|(c, g)| *c > 0x20 && g.to_u32() != 0)
                .filter_map(|(c, _)| char::from_u32(c))
                .filter(|c| !c.is_whitespace() && !c.is_control())
                .take(16)
                .collect();
            (!s.is_empty()).then_some(s)
        })
    };
    let mut axes: Vec<Axis> = font
        .axes()
        .iter()
        .take(64)
        .filter(|a| !a.is_hidden())
        .map(|a| Axis {
            tag: sfnt::tag_text(&a.tag().to_be_bytes()),
            name: name(&font, a.name().to_u16()).map_or_else(|| sfnt::tag_text(&a.tag().to_be_bytes()), line),
            min: a.min_value(),
            default: a.default_value(),
            max: a.max_value(),
        })
        .collect();
    let usual = super::shape::usual_weight(&font);
    if let Some(a) = axes.iter_mut().find(|a| a.tag == "wght") {
        a.default = usual.unwrap_or(a.default);
    }
    let style = match usual {
        // The file's own name, such as Light, describes one point of the whole range.
        Some(_) if attrs.style != Style::Normal => "Variable Italic".into(),
        Some(_) => "Variable".into(),
        None => style,
    };
    let class = classify::class(&Hints {
        family: &family,
        panose: os2.get(32..42).unwrap_or(&[]),
        family_class: os2.get(30).copied().unwrap_or(0),
        fixed_pitch: font.style_metrics().is_fixed_pitch.unwrap_or(false),
        symbol: map.unicode_is_symbol(),
    });
    let class = if class == Class::Unsorted && problems.iter().all(|p| p.severity != Severity::Damaged) {
        super::letter::class(&font).unwrap_or_default()
    } else {
        class
    };
    let full_name = line(name(&font, 4).unwrap_or_else(|| format!("{family} {style}")));
    Ok(FaceMeta {
        index,
        ps_name: line(name(&font, 6).unwrap_or_else(|| full_name.replace(' ', ""))),
        full_name,
        gdi_family: line(name(&font, 1).unwrap_or_else(|| family.clone())),
        version: line(name(&font, 5).unwrap_or_default()),
        weight: usual.unwrap_or(attrs.weight.value()).clamp(1.0, 1000.0) as u16,
        width: attrs.width.percentage(),
        italic: attrs.style != Style::Normal,
        class,
        foundry: line(
            name(&font, 8)
                .or_else(|| classify::vendor(&vendor).map(Into::into))
                .unwrap_or_default(),
        ),
        designer: line(name(&font, 9).unwrap_or_default()),
        licence: classify::licence(
            &name(&font, 13).unwrap_or_default(),
            &name(&font, 14).unwrap_or_default(),
            &copyright,
        ),
        embedding: classify::embedding(u16_at(os2, 8).unwrap_or(0)),
        glyphs: font.num_glyphs(),
        axes,
        features: sfnt::features(&raw).join(" "),
        langs: format!("{bits:x}"),
        sample,
        print: if problems.iter().any(|p| p.severity == Severity::Damaged) { vec![] } else { super::alike::print(&font) },
        problems,
        family,
        style,
    })
}

/// Draws a spread of glyphs, because a file can look sound and still hold broken shapes.
fn draw_test(font: &Font) -> Option<Problem> {
    let n = font.num_glyphs();
    let scaler = ScalerFont::force_unhinted(font.clone(), None);
    let step = (n / 96).max(1);
    let bad = (0..n)
        .step_by(step as usize)
        .filter(|&g| {
            scaler
                .outline(GlyphId::new(g))
                .is_some_and(|o| o.draw(DrawMemory::Scratch, &mut NullSink).is_err())
        })
        .count();
    (bad > 0).then(|| Problem::damaged("Some letter shapes are damaged and cannot be drawn."))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Instance {
    pub name: String,
    pub coords: Vec<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sheet {
    pub meta: FaceMeta,
    pub copyright: String,
    pub trademark: String,
    pub description: String,
    pub vendor_url: String,
    pub designer_url: String,
    pub licence_text: String,
    pub licence_url: String,
    pub vendor: String,
    pub instances: Vec<Instance>,
    pub upem: u16,
    pub ascender: f32,
    pub descender: f32,
    pub line_gap: f32,
    pub typo: Option<[f32; 3]>,
    pub win: Option<[f32; 2]>,
    pub x_height: Option<f32>,
    pub cap_height: Option<f32>,
    pub italic_angle: f32,
    pub underline: Option<[f32; 2]>,
    pub average_width: Option<f32>,
    pub outlines: String,
    pub characters: u32,
    pub tables: Vec<(String, usize)>,
}

pub fn sheet(data: &Bytes, index: u32, stem: &str) -> Result<Sheet, String> {
    let meta = read_face(data, index, stem)?;
    let raw = Face::open(data, index)?;
    let font = open(data, index)?;
    let m = *font.metrics();
    let s = *font.style_metrics();
    let v = |f: skrifa::raw::types::F48Dot16| f.to_f64() as f32;
    let line = m.hhea_line.or(m.typo_line);
    let text = |id| name(&font, id).unwrap_or_default();
    Ok(Sheet {
        copyright: text(0),
        trademark: text(7),
        description: text(10),
        vendor_url: text(11),
        designer_url: text(12),
        licence_text: text(13),
        licence_url: text(14),
        vendor: raw
            .table(b"OS/2")
            .and_then(|t| t.get(58..62))
            .map(sfnt::tag_text)
            .unwrap_or_default(),
        instances: font
            .named_instances()
            .iter()
            .take(500)
            .map(|i| Instance {
                name: name(&font, i.subfamily_name().to_u16()).unwrap_or_default(),
                coords: i.user_coords().collect(),
            })
            .collect(),
        upem: m.units_per_em,
        ascender: line.map_or(0.0, |l| v(l.ascender)),
        descender: line.map_or(0.0, |l| v(l.descender)),
        line_gap: line.map_or(0.0, |l| v(l.line_gap)),
        typo: m.typo_line.map(|l| [v(l.ascender), v(l.descender), v(l.line_gap)]),
        win: m.win_line.map(|l| [v(l.ascender), v(l.descender)]),
        x_height: m.x_height.map(v),
        cap_height: m.cap_height.map(v),
        italic_angle: s.italic_angle.map_or(0.0, |a| a.to_f64() as f32),
        underline: s.underline.map(|u| [v(u.position), v(u.thickness)]),
        average_width: m.average_char_width.map(v),
        outlines: if raw.has(b"CFF2") {
            "PostScript curves, variable"
        } else if raw.has(b"CFF ") {
            "PostScript curves"
        } else if raw.has(b"glyf") {
            "TrueType curves"
        } else {
            "Pictures"
        }
        .into(),
        characters: font.charmap().unicodes().take(200_000).count() as u32,
        tables: raw.tables.iter().map(|t| (sfnt::tag_text(&t.tag), t.len)).collect(),
        meta,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Glyph {
    pub id: u32,
    pub name: String,
    pub chars: Vec<u32>,
    pub advance: f32,
    /// SVG path in font units, y pointing up.
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlyphPage {
    pub total: u32,
    pub glyphs: Vec<Glyph>,
}

/// Outlines for one screenful of the glyph table. `find` matches a character, a code point
/// such as `U+00E9`, or part of a glyph name.
pub fn glyphs(font: &Font, start: u32, count: u32, find: &str) -> GlyphPage {
    use skrifa::font::glyph::outline::SvgSink;
    let mut chars: std::collections::HashMap<u32, Vec<u32>> = Default::default();
    for (c, g) in font.charmap().unicodes().take(200_000) {
        chars.entry(g.to_u32()).or_default().push(c);
    }
    let glyph_name = |g: u32| {
        font.glyph_name(GlyphId::new(g))
            .map(|n| n.to_string())
            .unwrap_or_default()
    };
    let find = find.trim();
    let ids: Vec<u32> = if find.is_empty() {
        (0..font.num_glyphs()).collect()
    } else {
        let code = find
            .strip_prefix("U+")
            .or_else(|| find.strip_prefix("u+"))
            .and_then(|h| u32::from_str_radix(h, 16).ok());
        let one = {
            let mut c = find.chars();
            match (c.next(), c.next()) {
                (Some(c), None) => Some(c as u32),
                _ => None,
            }
        };
        let lower = find.to_lowercase();
        (0..font.num_glyphs())
            .filter(|g| {
                let own = chars.get(g);
                if let Some(c) = code.or(one) {
                    return own.is_some_and(|o| o.contains(&c));
                }
                glyph_name(*g).to_lowercase().contains(&lower)
            })
            .collect()
    };
    let scaler = ScalerFont::force_unhinted(font.clone(), None);
    let metrics = font.glyph_metrics();
    let page = ids
        .iter()
        .skip(start as usize)
        .take(count.min(400) as usize)
        .map(|&g| {
            let id = GlyphId::new(g);
            let mut sink = SvgSink::with_precision(0);
            if let Some(o) = scaler.outline(id)
                && o.draw(DrawMemory::Scratch, &mut sink).is_err()
            {
                sink.clear();
            }
            Glyph {
                id: g,
                name: glyph_name(g),
                chars: chars.get(&g).cloned().unwrap_or_default(),
                advance: metrics.h_advance(id),
                path: sink.to_string(),
            }
        })
        .collect();
    GlyphPage {
        total: ids.len() as u32,
        glyphs: page,
    }
}
