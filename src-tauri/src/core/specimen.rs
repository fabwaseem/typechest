// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Specimen sheets. One layout is made once and drawn as either PDF or PNG, so the preview
//! in the app is exactly what is exported. Letters are drawn as shapes, never embedded as a
//! font file, which stays within every licence that limits embedding.
use super::meta::{self, Bytes};
use super::shape::{self, Run};
use serde::{Deserialize, Serialize};
use skrifa::font::Font;
use skrifa::font::glyph::outline::PathElement;
use std::collections::HashMap;
use std::io::Write;
use std::sync::Arc;

static LABEL_FONT: &[u8] = include_bytes!("../../resources/Geist.ttf");
const MAX_PAGES: usize = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Template {
    Family,
    Waterfall,
    Glyphs,
    Pairing,
    /// The font report of a client job.
    Report,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecFace {
    pub path: String,
    pub index: u32,
    pub family: String,
    pub style: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub axes: Vec<(String, f32)>,
    #[serde(default)]
    pub features: Vec<(String, u32)>,
    /// Shown when the font cannot set the chosen text.
    #[serde(default)]
    pub sample: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pairing {
    pub heading: String,
    pub deck: String,
    pub body: String,
    pub heading_size: f32,
    pub body_size: f32,
    pub heading_leading: f32,
    pub body_leading: f32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Report {
    pub title: String,
    pub client: String,
    pub date: String,
    pub files: Vec<String>,
    pub rows: Vec<ReportRow>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ReportRow {
    /// The name in the client's file.
    pub name: String,
    /// What was used, in one sentence.
    pub used: String,
    /// Position in `faces`.
    pub face: Option<usize>,
    pub words: String,
    pub licence: String,
    /// Use, verdict and reason.
    pub rulings: Vec<(String, String, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Spec {
    pub template: Template,
    pub faces: Vec<SpecFace>,
    pub text: String,
    /// `a4` or `letter`.
    pub paper: String,
    pub ink: String,
    pub ground: String,
    pub pairing: Option<Pairing>,
    #[serde(default)]
    pub report: Option<Report>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", tag = "kind")]
pub enum Output {
    Pdf,
    /// One page. `dpi` is 72 to 400.
    Png { page: usize, dpi: f32 },
}

type Rgb = [u8; 3];

enum Item {
    Text { font: usize, run: Run, x: f32, y: f32, size: f32, color: Rgb },
    Rule { x: f32, y: f32, w: f32, h: f32, color: Rgb },
}

struct Sheet {
    fonts: Vec<Font>,
    pages: Vec<Vec<Item>>,
    w: f32,
    h: f32,
    ground: Rgb,
}

fn hex(s: &str, or: Rgb) -> Rgb {
    let s = s.trim_start_matches('#');
    if s.len() != 6 || !s.is_ascii() {
        return or;
    }
    let b = |i: usize| u8::from_str_radix(&s[i..i + 2], 16);
    match (b(0), b(2), b(4)) {
        (Ok(r), Ok(g), Ok(bl)) => [r, g, bl],
        _ => or,
    }
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| (f32::from(a[i]) * (1.0 - t) + f32::from(b[i]) * t).round() as u8)
}

const MARGIN: f32 = 48.0;

/// Lays items out from the top of the page down.
struct Pen<'a> {
    s: &'a mut Sheet,
    y: f32,
    ink: Rgb,
    quiet: Rgb,
    rule: Rgb,
}

impl Pen<'_> {
    fn width(&self) -> f32 {
        self.s.w - 2.0 * MARGIN
    }
    fn page(&mut self) {
        self.s.pages.push(Vec::new());
        self.y = MARGIN;
    }
    fn full(&self) -> bool {
        self.s.pages.len() > MAX_PAGES
    }
    /// Starts a page when `h` points do not fit.
    fn need(&mut self, h: f32) {
        if self.s.pages.is_empty() || (self.y + h > self.s.h - MARGIN - 14.0 && self.y > MARGIN + 1.0) {
            self.page();
        }
    }
    fn put(&mut self, item: Item) {
        if let Some(p) = self.s.pages.last_mut() {
            p.push(item);
        }
    }
    fn text(&mut self, font: usize, run: Run, x: f32, y: f32, size: f32, color: Rgb) {
        self.put(Item::Text { font, run, x, y, size, color });
    }
    fn label(&mut self, text: &str, x: f32, y: f32, size: f32, max: f32) {
        let run = shape::clip(shape::run(&self.s.fonts[0], text, size, &[], 0.0), max);
        let color = self.quiet;
        self.text(0, run, x, y, size, color);
    }
    fn rule(&mut self, y: f32) {
        let (w, color) = (self.width(), self.rule);
        self.put(Item::Rule { x: MARGIN, y, w, h: 0.6, color });
    }
}

fn load(faces: &[SpecFace]) -> Result<Vec<Font>, String> {
    let mut files: HashMap<&str, Bytes> = HashMap::new();
    let mut out = vec![meta::open(&Arc::new(LABEL_FONT.to_vec()), 0)?];
    for f in faces {
        let data = match files.get(f.path.as_str()) {
            Some(d) => d.clone(),
            None => {
                let raw = std::fs::read(&f.path)
                    .map_err(|_| format!("{} {} can no longer be found on disk.", f.family, f.style))?;
                let d: Bytes = Arc::new(super::sfnt::unpack(raw)?.1);
                files.insert(&f.path, d.clone());
                d
            }
        };
        out.push(shape::variation(&meta::open(&data, f.index)?, &f.axes));
    }
    Ok(out)
}

fn covers(font: &Font, text: &str) -> bool {
    let map = font.charmap();
    text.chars()
        .filter(|c| !c.is_whitespace())
        .all(|c| map.map_unicode(c as u32).is_some_and(|g| g.to_u32() != 0))
}

/// Lists the named styles inside a variable font, unless one point of it was chosen.
fn with_named_styles(spec: &Spec) -> Spec {
    let mut out = spec.clone();
    out.faces = spec.faces.iter().flat_map(|f| named_styles(f).unwrap_or_else(|| vec![f.clone()])).collect();
    out
}
fn named_styles(f: &SpecFace) -> Option<Vec<SpecFace>> {
    if !f.axes.is_empty() {
        return None;
    }
    let data: Bytes = Arc::new(super::sfnt::unpack(std::fs::read(&f.path).ok()?).ok()?.1);
    let font = meta::open(&data, f.index).ok()?;
    let tags: Vec<String> = font.axes().iter().map(|a| a.tag().to_string()).collect();
    let list: Vec<SpecFace> = font
        .named_instances()
        .iter()
        .take(24)
        .filter_map(|i| {
            let style = meta::name(&font, i.subfamily_name().to_u16())?;
            Some(SpecFace { style, axes: tags.iter().cloned().zip(i.user_coords()).collect(), ..f.clone() })
        })
        .collect();
    (list.len() > 1).then_some(list)
}

fn layout(spec: &Spec) -> Result<Sheet, String> {
    if spec.faces.is_empty() && spec.template != Template::Report {
        return Err("Choose at least one font for the specimen.".into());
    }
    let spec = &if spec.template == Template::Family { with_named_styles(spec) } else { spec.clone() };
    let (w, h) = if spec.paper == "letter" { (612.0, 792.0) } else { (595.28, 841.89) };
    let (ink, ground) = (hex(&spec.ink, [20, 20, 22]), hex(&spec.ground, [255; 3]));
    let mut sheet = Sheet { fonts: load(&spec.faces)?, pages: vec![], w, h, ground };
    let mut p = Pen {
        s: &mut sheet,
        y: MARGIN,
        ink,
        quiet: mix(ink, ground, 0.4),
        rule: mix(ink, ground, 0.72),
    };
    match spec.template {
        Template::Family => family(&mut p, spec),
        Template::Waterfall => waterfall(&mut p, spec),
        Template::Glyphs => glyph_chart(&mut p, spec),
        Template::Pairing => pairing(&mut p, spec)?,
        Template::Report => report(&mut p, spec)?,
    }
    sheet.pages.truncate(MAX_PAGES);
    let n = sheet.pages.len();
    if spec.template != Template::Pairing {
        for i in 0..n {
            let run = shape::run(&sheet.fonts[0], &format!("{} of {n}", i + 1), 7.5, &[], 0.0);
            let (x, y) = (w - MARGIN - run.width, h - MARGIN + 12.0);
            sheet.pages[i].push(Item::Text { font: 0, run, x, y, size: 7.5, color: mix(ink, ground, 0.4) });
        }
    }
    Ok(sheet)
}

fn sample_for<'a>(spec: &'a Spec, i: usize, font: &Font) -> &'a str {
    match &spec.faces[i].sample {
        Some(s) if !covers(font, &spec.text) => s,
        _ => &spec.text,
    }
}

/// One line at the largest size that fits.
fn fitted(font: &Font, text: &str, features: &[(String, u32)], width: f32, max: f32) -> (Run, f32) {
    let probe = shape::run(font, text, 100.0, features, 0.0);
    let size = if probe.width > 0.0 { (width / probe.width * 100.0).min(max) } else { max };
    (shape::run(font, text, size, features, 0.0), size)
}

fn family(p: &mut Pen, spec: &Spec) {
    let mut start = 0;
    while start < spec.faces.len() && !p.full() {
        let name = &spec.faces[start].family;
        let end = start + spec.faces[start..].iter().take_while(|f| &f.family == name).count();
        let group = &spec.faces[start..end];
        // The regular style speaks for the family.
        let lead = start
            + group
                .iter()
                .position(|f| ["Regular", "Book", "Roman", "Normal"].contains(&f.style.as_str()))
                .unwrap_or(0);
        let font = p.s.fonts[lead + 1].clone();
        let (ink, width) = (p.ink, p.width());
        p.page();
        let title = if covers(&font, name) {
            name.as_str()
        } else {
            spec.faces[lead].sample.as_deref().unwrap_or(name)
        };
        let (run, size) = fitted(&font, title, &spec.faces[lead].features, width, 96.0);
        p.y += size * 0.95;
        p.text(lead + 1, run, MARGIN, p.y, size, ink);
        p.y += size * 0.3 + 14.0;
        let count = if group.len() == 1 { "1 style".into() } else { format!("{} styles", group.len()) };
        p.label(name, MARGIN, p.y, 9.0, width * 0.4);
        p.label(&count, MARGIN + width * 0.42, p.y, 9.0, width * 0.16);
        p.label(&spec.faces[lead].note, MARGIN + width * 0.6, p.y, 9.0, width * 0.4);
        p.y += 10.0;
        p.rule(p.y);
        p.y += 26.0;
        for size in [18.0, 10.5] {
            for l in shape::wrap(&font, sample_for(spec, lead, &font), size, &spec.faces[lead].features, width) {
                p.need(size * 1.4);
                let run = shape::run(&font, &l, size, &spec.faces[lead].features, 0.0);
                p.y += size * 0.9;
                p.text(lead + 1, run, MARGIN, p.y, size, ink);
                p.y += size * 0.5;
            }
            p.y += 12.0;
        }
        for (k, f) in group.iter().enumerate() {
            let i = start + k;
            p.need(40.0);
            p.rule(p.y);
            p.y += 27.0;
            p.label(&f.style, MARGIN, p.y, 8.0, 104.0);
            let font = p.s.fonts[i + 1].clone();
            let run = shape::run(&font, sample_for(spec, i, &font), 22.0, &f.features, 0.0);
            p.text(i + 1, shape::clip(run, width - 112.0), MARGIN + 112.0, p.y, 22.0, ink);
            p.y += 11.0;
        }
        p.y += 8.0;
        for set in ["ABCDEFGHIJKLMNOPQRSTUVWXYZ", "abcdefghijklmnopqrstuvwxyz", "0123456789 &@?!%$€£()"] {
            if !covers(&font, &set[..3]) {
                continue;
            }
            let (run, size) = fitted(&font, set, &[], width, 26.0);
            p.need(size * 1.5);
            p.y += size;
            p.text(lead + 1, run, MARGIN, p.y, size, ink);
            p.y += size * 0.45;
        }
        start = end;
    }
}

fn waterfall(p: &mut Pen, spec: &Spec) {
    for (i, f) in spec.faces.iter().enumerate() {
        if p.full() {
            return;
        }
        let font = p.s.fonts[i + 1].clone();
        let text = sample_for(spec, i, &font).lines().next().unwrap_or("").to_string();
        p.need(200.0);
        p.y += 10.0;
        p.label(&format!("{} {}", f.family, f.style), MARGIN, p.y, 10.0, p.width() * 0.6);
        p.y += 8.0;
        p.rule(p.y);
        p.y += 6.0;
        for size in [72.0, 60.0, 48.0, 36.0, 28.0, 22.0, 18.0, 14.0, 12.0, 10.0, 8.0, 6.0] {
            p.need(size * 1.25);
            p.y += size;
            p.label(&format!("{size}"), MARGIN, p.y, 7.0, 20.0);
            let run = shape::clip(shape::run(&font, &text, size, &f.features, 0.0), p.width() - 24.0);
            let ink = p.ink;
            p.text(i + 1, run, MARGIN + 24.0, p.y, size, ink);
            p.y += size * 0.25 + 2.0;
        }
        p.y += 20.0;
    }
}

fn glyph_chart(p: &mut Pen, spec: &Spec) {
    const COLS: usize = 12;
    for (i, f) in spec.faces.iter().enumerate() {
        let font = p.s.fonts[i + 1].clone();
        let mut cells: Vec<(u32, u32)> = font
            .charmap()
            .unicodes()
            .filter(|(c, _)| char::from_u32(*c).is_some_and(|c| !c.is_whitespace() && !c.is_control()))
            .take(6000)
            .map(|(c, g)| (c, g.to_u32()))
            .collect();
        cells.sort_unstable();
        p.page();
        p.y += 10.0;
        p.label(
            &format!("{} {}, {} characters", f.family, f.style, cells.len()),
            MARGIN,
            p.y,
            10.0,
            p.width(),
        );
        p.y += 8.0;
        let cell = p.width() / COLS as f32;
        let metrics = font.glyph_metrics();
        for row in cells.chunks(COLS) {
            if p.full() {
                return;
            }
            p.need(cell + 6.0);
            p.rule(p.y);
            for (k, (c, g)) in row.iter().enumerate() {
                let size = 22.0;
                let w = metrics.h_advance(skrifa::GlyphId::new(*g)) * size / f32::from(font.units_per_em());
                let x = MARGIN + k as f32 * cell;
                let run = Run { glyphs: vec![(*g, 0.0, 0.0)], width: w };
                let ink = p.ink;
                p.text(i + 1, run, x + (cell - w) / 2.0, p.y + 27.0, size, ink);
                p.label(&format!("{c:04X}"), x + 11.0, p.y + 39.0, 5.5, cell);
            }
            p.y += cell + 3.0;
        }
    }
}

fn report(p: &mut Pen, spec: &Spec) -> Result<(), String> {
    let r = spec.report.as_ref().ok_or("The report is empty.")?;
    let label = p.s.fonts[0].clone();
    let (width, ink, quiet) = (p.width(), p.ink, p.quiet);
    // Columns: the client's name for the font, then everything about it.
    let (left, right) = (MARGIN, MARGIN + width * 0.3);
    let wide = width * 0.7;
    let para = |p: &mut Pen, text: &str, x: f32, w: f32, size: f32, color: Rgb| {
        for l in shape::wrap(&label, text, size, &[], w) {
            p.need(size * 1.5);
            p.y += size * 1.35;
            let run = shape::clip(shape::run(&label, &l, size, &[], 0.0), w);
            p.text(0, run, x, p.y, size, color);
        }
    };
    p.page();
    para(p, &r.title, left, width, 24.0, ink);
    p.y += 4.0;
    let who = if r.client.is_empty() { r.date.clone() } else { format!("{}, {}", r.client, r.date) };
    para(p, &who, left, width, 10.0, quiet);
    p.y += 8.0;
    para(p, &format!("Fonts used in: {}", r.files.join(", ")), left, width, 9.0, ink);
    p.y += 16.0;
    for row in &r.rows {
        if p.full() {
            break;
        }
        p.need(96.0);
        p.rule(p.y);
        let (page, top) = (p.s.pages.len(), p.y);
        p.y += 6.0;
        para(p, &row.name, left, width * 0.27, 10.0, ink);
        para(p, &row.licence, left, width * 0.27, 8.0, quiet);
        let low = p.y;
        if p.s.pages.len() == page {
            p.y = top + 6.0;
        }
        if let Some(i) = row.face.filter(|i| *i < spec.faces.len()) {
            let font = p.s.fonts[i + 1].clone();
            let text = if row.words.is_empty() || !covers(&font, &row.words) { "Hamburgefonstiv 0123" } else { &row.words };
            p.y += 21.0;
            p.text(i + 1, shape::clip(shape::run(&font, text, 20.0, &[], 0.0), wide), right, p.y, 20.0, ink);
            p.y += 6.0;
        }
        para(p, &row.used, right, wide, 9.0, ink);
        p.y += 3.0;
        for (kind, verdict, why) in &row.rulings {
            para(p, &format!("{kind}: {verdict}. {why}"), right, wide, 8.0, if verdict == "Allowed" { quiet } else { ink });
        }
        if p.s.pages.len() == page {
            p.y = p.y.max(low);
        }
        p.y += 14.0;
    }
    p.need(40.0);
    p.rule(p.y);
    p.y += 4.0;
    para(
        p,
        "Typechest reads the licence text and settings stored in each font, and the licences noted by its user. This report is a check, not legal advice.",
        left,
        width,
        8.0,
        quiet,
    );
    Ok(())
}

fn pairing(p: &mut Pen, spec: &Spec) -> Result<(), String> {
    let t = spec.pairing.as_ref().ok_or("The pairing has no text.")?;
    let [head, body] = spec.faces.as_slice() else {
        return Err("A pairing needs one heading font and one text font.".into());
    };
    let (hf, bf) = (p.s.fonts[1].clone(), p.s.fonts[2].clone());
    let (width, ink) = (p.width(), p.ink);
    p.page();
    let block = |p: &mut Pen, font: usize, f: &Font, text: &str, size: f32, lead: f32, x: f32, w: f32, feats: &[(String, u32)], color: Rgb| {
        for l in shape::wrap(f, text, size, feats, w) {
            p.y += size * lead;
            let run = shape::run(f, &l, size, feats, 0.0);
            p.text(font, run, x, p.y, size, color);
        }
    };
    let hs = t.heading_size.clamp(8.0, 200.0) * 0.75;
    let bs = t.body_size.clamp(6.0, 60.0) * 0.75;
    p.y += 24.0;
    block(p, 1, &hf, &t.heading, hs, t.heading_leading.clamp(0.7, 3.0), MARGIN, width, &head.features, ink);
    p.y += hs * 0.4 + 6.0;
    let quiet = p.quiet;
    block(p, 2, &bf, &t.deck, bs * 1.35, 1.4, MARGIN, width * 0.86, &body.features, quiet);
    p.y += 22.0;
    // Text in two columns of equal length.
    let (gap, lead) = (22.0, t.body_leading.clamp(0.8, 3.0));
    let col = (width - gap) / 2.0;
    let lines = shape::wrap(&bf, &t.body, bs, &body.features, col);
    let rows = lines.len().div_ceil(2).min(((p.s.h - MARGIN * 2.0 - p.y) / (bs * lead)).max(1.0) as usize);
    let top = p.y;
    for (i, l) in lines.iter().take(rows * 2).enumerate() {
        let run = shape::run(&bf, l, bs, &body.features, 0.0);
        let x = MARGIN + (i / rows) as f32 * (col + gap);
        p.text(2, run, x, top + ((i % rows) + 1) as f32 * bs * lead, bs, ink);
    }
    let end = top + rows as f32 * bs * lead;
    // Both alphabets stand at the foot of the page when there is room.
    let foot = p.s.h - MARGIN - 14.0;
    if foot - end > 190.0 {
        for (i, (f, face)) in [(&hf, head), (&bf, body)].into_iter().enumerate() {
            let x = MARGIN + i as f32 * (col + gap);
            let sets = ["Aa", "ABCDEFGHIJKLM", "NOPQRSTUVWXYZ", "abcdefghijklm", "nopqrstuvwxyz", "0123456789 &?!"];
            let mut y = foot - 14.0;
            for (k, set) in sets.iter().enumerate().rev().filter(|(_, s)| covers(f, s)) {
                let (run, size) = fitted(f, set, &face.features, col, if k == 0 { 64.0 } else { 17.0 });
                p.text(i + 1, run, x, y, size, ink);
                y -= if k == 1 { 34.0 } else { 23.0 };
            }
        }
    }
    let y = p.s.h - MARGIN;
    p.rule(y - 14.0);
    p.label(&format!("Heading: {} {}", head.family, head.style), MARGIN, y, 8.0, col);
    p.label(&format!("Text: {} {}", body.family, body.style), MARGIN + col + gap, y, 8.0, col);
    Ok(())
}

pub struct Made {
    pub bytes: Vec<u8>,
    pub pages: usize,
}

pub fn make(spec: &Spec, output: &Output) -> Result<Made, String> {
    let sheet = layout(spec)?;
    let pages = sheet.pages.len();
    let bytes = match output {
        Output::Pdf => pdf(&sheet, spec)?,
        Output::Png { page, dpi } => png(&sheet, *page, *dpi)?,
    };
    Ok(Made { bytes, pages })
}

type Cache = HashMap<(usize, u32), Vec<PathElement>>;

fn num(out: &mut Vec<u8>, v: f32) {
    let v = if v.is_finite() { (v * 1000.0).round() / 1000.0 } else { 0.0 };
    let _ = write!(out, "{v} ");
}

fn pdf(s: &Sheet, spec: &Spec) -> Result<Vec<u8>, String> {
    use pdf_writer::{Filter, Pdf, Rect, Ref, TextStr};
    let n = s.pages.len() as i32;
    let (catalog, tree, info) = (Ref::new(1), Ref::new(2), Ref::new(3));
    let page_ref = |i: i32| Ref::new(4 + i * 2);
    let mut pdf = Pdf::new();
    pdf.catalog(catalog).pages(tree);
    pdf.pages(tree).kids((0..n).map(page_ref)).count(n);
    let title = spec.faces.first().map_or("Specimen", |f| f.family.as_str());
    pdf.document_info(info)
        .title(TextStr(&format!("{title} specimen")))
        .creator(TextStr("Typechest"));
    let mut cache = Cache::new();
    for (i, items) in s.pages.iter().enumerate() {
        let i = i as i32;
        let content = Ref::new(5 + i * 2);
        let mut page = pdf.page(page_ref(i));
        page.parent(tree)
            .media_box(Rect::new(0.0, 0.0, s.w, s.h))
            .contents(content);
        page.resources();
        drop(page);
        let mut c = Vec::new();
        let fill = |c: &mut Vec<u8>, color: Rgb| {
            for v in color {
                num(c, f32::from(v) / 255.0);
            }
            c.extend(b"rg\n");
        };
        fill(&mut c, s.ground);
        let _ = writeln!(c, "0 0 {} {} re f", s.w, s.h);
        for item in items {
            match item {
                Item::Rule { x, y, w, h, color } => {
                    fill(&mut c, *color);
                    for v in [*x, s.h - y - h, *w, *h] {
                        num(&mut c, v);
                    }
                    c.extend(b"re f\n");
                }
                Item::Text { font, run, x, y, size, color } => {
                    fill(&mut c, *color);
                    let f = &s.fonts[*font];
                    let k = size / f32::from(f.units_per_em());
                    for (g, gx, gy) in &run.glyphs {
                        let path = cache.entry((*font, *g)).or_insert_with(|| shape::outline(f, *g));
                        if path.is_empty() {
                            continue;
                        }
                        let (ox, oy) = (x + gx, s.h - y + gy);
                        let mut last = (0.0, 0.0);
                        for e in path.iter() {
                            let pt = |c: &mut Vec<u8>, px: f32, py: f32| {
                                num(c, ox + px * k);
                                num(c, oy + py * k);
                            };
                            match *e {
                                PathElement::MoveTo { x, y } => {
                                    pt(&mut c, x, y);
                                    c.extend(b"m ");
                                    last = (x, y);
                                }
                                PathElement::LineTo { x, y } => {
                                    pt(&mut c, x, y);
                                    c.extend(b"l ");
                                    last = (x, y);
                                }
                                PathElement::QuadTo { cx0, cy0, x, y } => {
                                    // PDF has only cubic curves.
                                    let t = 2.0 / 3.0;
                                    pt(&mut c, last.0 + t * (cx0 - last.0), last.1 + t * (cy0 - last.1));
                                    pt(&mut c, x + t * (cx0 - x), y + t * (cy0 - y));
                                    pt(&mut c, x, y);
                                    c.extend(b"c ");
                                    last = (x, y);
                                }
                                PathElement::CurveTo { cx0, cy0, cx1, cy1, x, y } => {
                                    pt(&mut c, cx0, cy0);
                                    pt(&mut c, cx1, cy1);
                                    pt(&mut c, x, y);
                                    c.extend(b"c ");
                                    last = (x, y);
                                }
                                PathElement::Close => c.extend(b"h "),
                            }
                        }
                        c.extend(b"f\n");
                    }
                }
            }
        }
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        let packed = z
            .write_all(&c)
            .and_then(|()| z.finish())
            .map_err(|_| "The PDF could not be compressed.")?;
        pdf.stream(content, &packed).filter(Filter::FlateDecode);
    }
    Ok(pdf.finish())
}

fn png(s: &Sheet, page: usize, dpi: f32) -> Result<Vec<u8>, String> {
    use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Transform};
    let scale = dpi.clamp(36.0, 400.0) / 72.0;
    let items = s.pages.get(page).ok_or("The specimen has no such page.")?;
    let mut map = Pixmap::new((s.w * scale).round() as u32, (s.h * scale).round() as u32)
        .ok_or("The picture is too large.")?;
    let color = |c: Rgb| Color::from_rgba8(c[0], c[1], c[2], 255);
    map.fill(color(s.ground));
    let mut cache: HashMap<(usize, u32), Option<tiny_skia::Path>> = HashMap::new();
    for item in items {
        let mut paint = Paint { anti_alias: true, ..Paint::default() };
        match item {
            Item::Rule { x, y, w, h, color: c } => {
                paint.set_color(color(*c));
                if let Some(r) = tiny_skia::Rect::from_xywh(x * scale, y * scale, w * scale, (h * scale).max(1.0)) {
                    map.fill_rect(r, &paint, Transform::identity(), None);
                }
            }
            Item::Text { font, run, x, y, size, color: c } => {
                paint.set_color(color(*c));
                let f = &s.fonts[*font];
                let k = size / f32::from(f.units_per_em()) * scale;
                for (g, gx, gy) in &run.glyphs {
                    let path = cache.entry((*font, *g)).or_insert_with(|| {
                        let mut b = PathBuilder::new();
                        for e in shape::outline(f, *g) {
                            match e {
                                PathElement::MoveTo { x, y } => b.move_to(x, y),
                                PathElement::LineTo { x, y } => b.line_to(x, y),
                                PathElement::QuadTo { cx0, cy0, x, y } => b.quad_to(cx0, cy0, x, y),
                                PathElement::CurveTo { cx0, cy0, cx1, cy1, x, y } => b.cubic_to(cx0, cy0, cx1, cy1, x, y),
                                PathElement::Close => b.close(),
                            }
                        }
                        b.finish()
                    });
                    if let Some(path) = path {
                        let t = Transform::from_row(k, 0.0, 0.0, -k, (x + gx) * scale, (y - gy) * scale);
                        map.fill_path(path, &paint, FillRule::Winding, t, None);
                    }
                }
            }
        }
    }
    map.encode_png().map_err(|_| "The picture could not be written.".into())
}
