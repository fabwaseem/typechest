// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Text to positioned glyph outlines, shared by every specimen page and picture.
use harfrust::{Buffer, Feature, ShapeOptions, ShaperFont, Tag, shape};
use skrifa::font::Font;
use skrifa::font::glyph::outline::PathElement;
use skrifa::{DrawMemory, GlyphId, ScalerFont};

#[derive(Debug, Clone, Default)]
pub struct Run {
    pub glyphs: Vec<(u32, f32, f32)>,
    pub width: f32,
}

/// Where a variable font starts in Typechest: regular, or as near as it goes. Some files
/// open at Thin or Black, which says little about the family.
pub fn usual_weight(font: &Font) -> Option<f32> {
    let axes = font.axes();
    let a = axes.iter().find(|a| a.tag() == Tag::new(b"wght"))?;
    Some(400f32.clamp(a.min_value(), a.max_value().max(a.min_value())))
}

pub fn variation(font: &Font, axes: &[(String, f32)]) -> Font {
    let mut settings: Vec<(Tag, f32)> = axes
        .iter()
        .filter_map(|(t, v)| Some((Tag::new_checked(t.as_bytes()).ok()?, *v)))
        .collect();
    if let Some(w) = usual_weight(font)
        && !axes.iter().any(|(t, _)| t == "wght")
    {
        settings.push((Tag::new(b"wght"), w));
    }
    if settings.is_empty() {
        return font.clone();
    }
    font.instance_builder().variations(settings).build()
}

/// Positions are in points, y pointing up from the baseline.
pub fn run(font: &Font, text: &str, size: f32, features: &[(String, u32)], tracking: f32) -> Run {
    let text: String = text.chars().take(4000).collect();
    let mut buffer = Buffer::new();
    buffer.push_str(&text);
    buffer.guess_segment_properties();
    let features: Vec<Feature> = features
        .iter()
        .filter_map(|(t, v)| Some(Feature::new(Tag::new_checked(t.as_bytes()).ok()?, *v, ..)))
        .collect();
    let shaper = ShaperFont::new(font);
    if shape(&shaper, &mut buffer, ShapeOptions::new().features(&features)).is_err() {
        return Run::default();
    }
    let k = size / f32::from(font.units_per_em().max(1));
    let (mut x, mut y) = (0.0, 0.0);
    let glyphs = buffer
        .glyph_infos()
        .iter()
        .zip(buffer.glyph_positions())
        .map(|(i, p)| {
            let at = (
                i.glyph_id,
                x + p.x_offset as f32 * k,
                y + p.y_offset as f32 * k,
            );
            x += p.x_advance as f32 * k + tracking * size;
            y += p.y_advance as f32 * k;
            at
        })
        .collect();
    Run { glyphs, width: x }
}

/// Keeps the glyphs that fit, for lines that should run off the page edge.
pub fn clip(mut r: Run, width: f32) -> Run {
    if r.width > width {
        let n = r.glyphs.iter().skip(1).position(|g| g.1 > width);
        if let Some(n) = n {
            r.glyphs.truncate(n);
        } else {
            r.glyphs.pop();
        }
        r.width = width;
    }
    r
}

/// One glyph in font units.
pub fn outline(font: &Font, glyph: u32) -> Vec<PathElement> {
    let mut out: Vec<PathElement> = Vec::new();
    let scaler = ScalerFont::force_unhinted(font.clone(), None);
    if let Some(o) = scaler.outline(GlyphId::new(glyph))
        && o.draw(DrawMemory::Scratch, &mut out).is_err()
    {
        out.clear();
    }
    out
}

/// Breaks text into lines no wider than `width`. Words longer than a line get their own.
pub fn wrap(font: &Font, text: &str, size: f32, features: &[(String, u32)], width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for para in text.lines() {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let next = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if !line.is_empty() && run(font, &next, size, features, 0.0).width > width {
                lines.push(std::mem::replace(&mut line, word.to_string()));
            } else {
                line = next;
            }
            if lines.len() > 2000 {
                return lines;
            }
        }
        lines.push(line);
    }
    lines
}
