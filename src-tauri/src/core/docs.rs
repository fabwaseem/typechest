// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Lists the fonts a document needs. Reads Word, PowerPoint, InDesign, Illustrator, Photoshop, PDF
//! and SVG files without opening them in
//! another program, following styles and themes so only fonts really in use are listed.
use quick_xml::events::{BytesStart, Event};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{Cursor, Read};

pub(super) const MAX_PART: u64 = 64 * 1024 * 1024;
pub(super) const MAX_TOTAL: u64 = 400 * 1024 * 1024;

/// One font a document asks for, with everything the document reveals about it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Need {
    /// The name exactly as the document gives it.
    pub name: String,
    /// The document carries its own copy.
    pub embedded: bool,
    /// The font's exact PostScript name, when the document gives it beside the family.
    pub ps: Option<String>,
    /// The version the document was made with.
    pub version: String,
    /// Some of the text set in it.
    pub words: String,
    /// Ten numbers that describe its looks. Office files keep them for missing fonts.
    pub panose: Vec<u8>,
    pub weight: Option<u16>,
    pub italic: bool,
    pub fixed: bool,
    /// Its letters as drawn in a PDF, most used first.
    pub letters: Vec<super::alike::Letter>,
}

impl Need {
    pub fn new(name: &str) -> Self {
        Self { name: name.into(), ..Self::default() }
    }
    pub fn set_words(&mut self, w: &str) {
        self.words.clear();
        self.add_words(w);
    }
    pub fn add_words(&mut self, w: &str) {
        for x in w.split_whitespace() {
            // A run without spaces is cut, so one long line does not hide everything.
            let room = 400usize.saturating_sub(self.words.chars().count() + 1);
            if room < x.chars().count() && (room < 40 || x.chars().count() < 60) {
                break;
            }
            let x: String = x.chars().take(room.min(120)).collect();
            if !self.words.is_empty() {
                self.words.push(' ');
            }
            self.words.push_str(&x);
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocFonts {
    pub kind: String,
    pub needs: Vec<Need>,
}

#[derive(Default)]
pub(super) struct Found(BTreeMap<String, Need>);
impl Found {
    pub(super) fn add(&mut self, name: &str, embedded: bool) -> Option<&mut Need> {
        let name: String = name.chars().filter(|c| !c.is_control()).take(200).collect();
        let name = name.trim();
        if name.is_empty() || self.0.len() >= 5000 {
            return None;
        }
        let n = self.0.entry(name.to_string()).or_insert_with(|| Need::new(name));
        n.embedded |= embedded;
        Some(n)
    }
    pub(super) fn done(self, kind: &str) -> DocFonts {
        DocFonts { kind: kind.into(), needs: self.0.into_values().collect() }
    }
}

fn panose(hex: &str) -> Vec<u8> {
    let b: Vec<u8> = (0..10).filter_map(|i| u8::from_str_radix(hex.get(i * 2..i * 2 + 2)?, 16).ok()).collect();
    if b.len() == 10 { b } else { vec![] }
}

pub fn scan(bytes: &[u8]) -> Result<DocFonts, String> {
    if bytes.starts_with(b"%PDF") || bytes.get(..1024.min(bytes.len())).is_some_and(|h| h.windows(5).any(|w| w == b"%PDF-")) {
        return super::pdf::scan(bytes);
    }
    if bytes.starts_with(b"8BPS") {
        return super::adobe::psd(bytes);
    }
    if bytes.starts_with(&[0x06, 0x06, 0xED, 0xF5, 0xD8, 0x1D, 0x46, 0xE5]) {
        return super::adobe::indd(bytes);
    }
    if bytes.starts_with(b"PK\x03\x04") {
        return office(bytes);
    }
    if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
        return Err("This is an older Word or PowerPoint file, or one with a password. Save it as DOCX or PPTX without a password, then scan that.".into());
    }
    if bytes.starts_with(&[0x1F, 0x8B]) {
        let mut out = Vec::new();
        flate2::read::GzDecoder::new(bytes)
            .take(MAX_PART)
            .read_to_end(&mut out)
            .map_err(|_| "The compressed SVG cannot be unpacked.")?;
        return svg(&String::from_utf8_lossy(&out));
    }
    let text = match bytes {
        [0xFF, 0xFE, rest @ ..] => String::from_utf16_lossy(&rest.as_chunks().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>()),
        [0xFE, 0xFF, rest @ ..] => String::from_utf16_lossy(&rest.as_chunks().0.iter().map(|c| u16::from_be_bytes(*c)).collect::<Vec<_>>()),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    };
    if text.contains("<svg") {
        return svg(&text);
    }
    Err("Typechest reads Word, PowerPoint, InDesign, Illustrator, Photoshop, PDF and SVG files. This is none of them.".into())
}

type Attrs = HashMap<String, String>;

fn local(name: &str) -> String {
    name.rsplit(':').next().unwrap_or(name).to_string()
}

fn attrs(e: &BytesStart) -> Attrs {
    e.attributes()
        .with_checks(false)
        .flatten()
        .map(|a| {
            let v = a.value.into_owned();
            let v = quick_xml::escape::unescape(&v).map(|u| u.into_owned()).unwrap_or(v);
            (local(a.key.as_ref()), v)
        })
        .collect()
}

pub(super) enum Node<'a> {
    /// `true` when the element has no content.
    Open(String, Attrs, bool),
    Text(&'a str),
    Close(String),
}

pub(super) fn walk(xml: &str, mut visit: impl FnMut(Node)) -> Result<(), String> {
    let mut r = quick_xml::Reader::from_str(xml);
    r.config_mut().check_end_names = false;
    // “&amp;” splits a text into pieces, which belong together again.
    let mut text = String::new();
    loop {
        let event = r.read_event();
        match &event {
            Ok(Event::Text(t)) => {
                text.push_str(t.as_ref());
                continue;
            }
            Ok(Event::CData(t)) => {
                text.push_str(t.as_ref());
                continue;
            }
            Ok(Event::GeneralRef(e)) => {
                let raw = format!("&{};", AsRef::<str>::as_ref(e));
                text.push_str(&quick_xml::escape::unescape(&raw).unwrap_or_default());
                continue;
            }
            _ => {}
        }
        if !text.is_empty() {
            visit(Node::Text(&text));
            text.clear();
        }
        match event {
            Ok(Event::Start(e)) => visit(Node::Open(local(e.name().as_ref()), attrs(&e), false)),
            Ok(Event::Empty(e)) => visit(Node::Open(local(e.name().as_ref()), attrs(&e), true)),
            Ok(Event::End(e)) => visit(Node::Close(local(e.name().as_ref()))),
            Ok(Event::Eof) => return Ok(()),
            Ok(_) => {}
            Err(_) => return Err("Part of this document is damaged and cannot be read.".into()),
        }
    }
}

pub(super) struct Package<'a> {
    zip: zip::ZipArchive<Cursor<&'a [u8]>>,
    read: u64,
}
impl Package<'_> {
    pub(super) fn names(&self, prefix: &str) -> Vec<String> {
        self.zip
            .file_names()
            .flatten()
            .filter(|n| n.starts_with(prefix) && n.ends_with(".xml") && !n.contains("/_rels/"))
            .map(|n| n.to_string())
            .collect()
    }
    pub(super) fn part(&mut self, name: &str) -> Result<Option<String>, String> {
        let Ok(f) = self.zip.by_name(name) else { return Ok(None) };
        let mut out = Vec::new();
        f.take(MAX_PART + 1)
            .read_to_end(&mut out)
            .map_err(|_| "Part of this document is damaged and cannot be read.")?;
        self.read += out.len() as u64;
        if out.len() as u64 > MAX_PART || self.read > MAX_TOTAL {
            return Err("This document unpacks to far more data than expected, so it was not read.".into());
        }
        Ok(Some(String::from_utf8_lossy(&out).into_owned()))
    }
}

fn office(bytes: &[u8]) -> Result<DocFonts, String> {
    let zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| "The document is cut short or damaged.")?;
    let mut p = Package { zip, read: 0 };
    if let Some(main) = p.part("word/document.xml")? {
        docx(&mut p, main)
    } else if p.zip.index_for_name("ppt/presentation.xml").is_some() {
        pptx(&mut p)
    } else if p.zip.index_for_name("designmap.xml").is_some() {
        super::adobe::idml(&mut p)
    } else {
        Err("This is not a Word, PowerPoint or InDesign document.".into())
    }
}

/// Major and minor faces of a theme for Latin, East Asian and complex scripts.
fn theme(xml: &str) -> Result<HashMap<String, String>, String> {
    let mut out = HashMap::new();
    let mut set = "";
    walk(xml, |n| match n {
        Node::Open(t, a, _) => match t.as_str() {
            "majorFont" => set = "major",
            "minorFont" => set = "minor",
            "latin" | "ea" | "cs" if !set.is_empty() => {
                if let Some(f) = a.get("typeface").filter(|f| !f.is_empty()) {
                    out.insert(format!("{set}-{t}"), f.clone());
                }
            }
            _ => {}
        },
        Node::Close(t) if t == "majorFont" || t == "minorFont" => set = "",
        _ => {}
    })?;
    Ok(out)
}

#[derive(Default, Clone)]
struct Fonts {
    latin: Vec<String>,
    asian: Vec<String>,
    complex: Vec<String>,
}

fn run_fonts(a: &Attrs, theme: &HashMap<String, String>, out: &mut Fonts) {
    let themed = |key: &str, kind: &str| -> Option<String> {
        let set = if a.get(key)?.starts_with("major") { "major" } else { "minor" };
        theme.get(&format!("{set}-{kind}")).cloned()
    };
    // A theme reference wins over a plain name on the same run.
    let pick = |key: &str, theme_key: &str, kind: &str| match a.get(theme_key) {
        Some(_) => themed(theme_key, kind),
        None => a.get(key).cloned(),
    };
    out.latin.extend(pick("ascii", "asciiTheme", "latin"));
    out.latin.extend(pick("hAnsi", "hAnsiTheme", "latin"));
    out.asian.extend(pick("eastAsia", "eastAsiaTheme", "ea"));
    out.complex.extend(pick("cs", "cstheme", "cs"));
}

fn docx(p: &mut Package, main: String) -> Result<DocFonts, String> {
    let theme = match p.names("word/theme/").first().cloned() {
        Some(n) => theme(&p.part(&n)?.unwrap_or_default())?,
        None => HashMap::new(),
    };
    let mut found = Found::default();
    let (mut used, mut styles) = (Fonts::default(), HashSet::<String>::new());
    let (mut asian, mut complex) = (false, false);
    let mut parts = vec![main];
    for n in p.names("word/") {
        let base = n.trim_start_matches("word/");
        if ["header", "footer", "footnotes", "endnotes", "comments"].iter().any(|k| base.starts_with(k))
            && let Some(x) = p.part(&n)?
        {
            parts.push(x);
        }
    }
    // Words with a font of their own, and words that follow their style.
    let mut own: HashMap<String, String> = HashMap::new();
    let mut styled: HashMap<String, String> = HashMap::new();
    for xml in &parts {
        let (mut para, mut run, mut inside, mut text) = (String::new(), None::<String>, false, false);
        walk(xml, |n| match n {
            Node::Open(t, a, empty) => match t.as_str() {
                "p" => para.clear(),
                "r" if !empty => {
                    inside = true;
                    run = None;
                }
                "t" => text = !empty,
                "rFonts" => {
                    let mut f = Fonts::default();
                    run_fonts(&a, &theme, &mut f);
                    if inside {
                        run = f.latin.first().cloned();
                    }
                    used.latin.extend(f.latin);
                    used.asian.extend(f.asian);
                    used.complex.extend(f.complex);
                }
                "pStyle" => {
                    para = a.get("val").cloned().unwrap_or_default();
                    styles.insert(para.clone());
                }
                "rStyle" | "tblStyle" => styles.extend(a.get("val").cloned()),
                "sym" => used.latin.extend(a.get("font").cloned()),
                _ => {}
            },
            Node::Text(t) => {
                if text {
                    let w = match &run {
                        Some(f) => own.entry(f.clone()).or_default(),
                        None => styled.entry(para.clone()).or_default(),
                    };
                    if w.len() < 4000 {
                        w.push_str(t);
                        w.push(' ');
                    }
                }
                for c in t.chars() {
                    asian |= matches!(c as u32, 0x2E80..=0x9FFF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF | 0x20000..=0x3FFFF);
                    complex |= matches!(c as u32, 0x0590..=0x0EFF | 0x1000..=0x109F | 0x1780..=0x17FF);
                }
            }
            Node::Close(t) if t == "r" => inside = false,
            Node::Close(t) if t == "t" => text = false,
            Node::Close(_) => {}
        })?;
    }
    // Styles in use, with everything they build on.
    let mut defs: HashMap<String, (Fonts, Option<String>)> = HashMap::new();
    let mut defaults = Fonts::default();
    let mut normal = String::new();
    if let Some(xml) = p.part("word/styles.xml")? {
        let mut current: Option<String> = None;
        walk(&xml, |n| match n {
            Node::Open(t, a, _) => match t.as_str() {
                "style" => {
                    current = a.get("styleId").cloned();
                    if let Some(id) = &current {
                        if a.get("default").is_some_and(|d| d == "1" || d == "true")
                            && a.get("type").is_some_and(|t| t == "paragraph")
                        {
                            styles.insert(id.clone());
                            normal.clone_from(id);
                        }
                        defs.entry(id.clone()).or_default();
                    }
                }
                "basedOn" => {
                    if let Some(d) = current.as_ref().and_then(|c| defs.get_mut(c)) {
                        d.1 = a.get("val").cloned();
                    }
                }
                "rFonts" => match current.as_ref().and_then(|c| defs.get_mut(c)) {
                    Some(d) => run_fonts(&a, &theme, &mut d.0),
                    None => run_fonts(&a, &theme, &mut defaults),
                },
                _ => {}
            },
            Node::Close(t) if t == "style" => current = None,
            _ => {}
        })?;
    }
    let mut plain = styles.is_empty();
    let mut give = |font: Option<&String>, words: Option<&String>| {
        if let (Some(f), Some(w)) = (font, words) {
            own.entry(f.clone()).or_default().push_str(w);
        }
    };
    for id in &styles {
        let mut mine = None;
        let (mut at, mut seen, mut named) = (Some(id.clone()), HashSet::new(), false);
        while let Some(s) = at.take().filter(|s| seen.insert(s.clone())) {
            let Some((f, base)) = defs.get(&s) else { break };
            // The closest style that names a font decides.
            if !named && !f.latin.is_empty() {
                used.latin.extend(f.latin.clone());
                mine = f.latin.first().cloned();
                named = true;
            }
            used.asian.extend(f.asian.clone());
            used.complex.extend(f.complex.clone());
            at = base.clone();
        }
        plain |= !named;
        let mine = mine.or_else(|| defaults.latin.first().cloned());
        give(mine.as_ref(), styled.get(id));
        if *id == normal {
            give(mine.as_ref(), styled.get(""));
        }
    }
    if plain {
        used.latin.extend(defaults.latin);
    }
    used.asian.extend(defaults.asian);
    used.complex.extend(defaults.complex);
    for f in &used.latin {
        found.add(f, false);
    }
    if asian {
        used.asian.iter().for_each(|f| _ = found.add(f, false));
    }
    if complex {
        used.complex.iter().for_each(|f| _ = found.add(f, false));
    }
    if let Some(xml) = p.part("word/fontTable.xml")? {
        let mut current = String::new();
        walk(&xml, |n| {
            if let Node::Open(t, a, _) = n {
                if t == "font" {
                    current = a.get("name").cloned().unwrap_or_default();
                } else if let Some(n) = found.0.get_mut(current.trim()) {
                    if t.starts_with("embed") {
                        n.embedded = true;
                    } else if t == "panose1" {
                        n.panose = panose(a.get("val").map_or("", |s| s));
                    } else if t == "pitch" {
                        n.fixed = a.get("val").is_some_and(|v| v == "fixed");
                    }
                }
            }
        })?;
    }
    for (f, w) in &own {
        if let Some(n) = found.0.get_mut(f.trim()) {
            n.add_words(w);
        }
    }
    Ok(found.done("Word document"))
}

fn pptx(p: &mut Package) -> Result<DocFonts, String> {
    let mut found = Found::default();
    let mut names = p.names("ppt/theme/");
    names.sort();
    let theme = match names.first().cloned() {
        Some(n) => theme(&p.part(&n)?.unwrap_or_default())?,
        None => HashMap::new(),
    };
    for set in ["major-latin", "minor-latin"] {
        if let Some(f) = theme.get(set) {
            found.add(f, false);
        }
    }
    let mut parts = p.names("ppt/slides/");
    parts.extend(p.names("ppt/slideMasters/"));
    // Layouts come with every template, so only their explicit choices on used slides matter
    // to the reader. Slides and masters are what is shown.
    for n in parts {
        let Some(xml) = p.part(&n)? else { continue };
        let slide = n.starts_with("ppt/slides/");
        let (mut title, mut run, mut text) = (false, None::<String>, false);
        walk(&xml, |n| match n {
            Node::Open(t, a, empty) => match t.as_str() {
                "sp" => title = false,
                "ph" => title = a.get("type").is_some_and(|t| t == "title" || t == "ctrTitle"),
                "r" => run = None,
                "t" => text = !empty,
                "latin" | "ea" | "cs" | "sym" | "buFont" => {
                    if let Some(f) = a.get("typeface").filter(|f| !f.starts_with('+')) {
                        if t == "latin" {
                            run = Some(f.clone());
                        }
                        if let Some(n) = found.add(f, false)
                            && n.panose.is_empty()
                        {
                            n.panose = panose(a.get("panose").map_or("", |s| s));
                        }
                    }
                }
                _ => {}
            },
            Node::Text(w) if text && slide => {
                let f = run.as_ref().or_else(|| theme.get(if title { "major-latin" } else { "minor-latin" }));
                if let Some(n) = f.and_then(|f| found.0.get_mut(f.trim())) {
                    n.add_words(w);
                }
            }
            Node::Close(t) if t == "t" => text = false,
            _ => {}
        })?;
    }
    if let Some(xml) = p.part("ppt/presentation.xml")? {
        let mut inside = false;
        walk(&xml, |n| match n {
            Node::Open(t, a, empty) => {
                if t == "embeddedFont" {
                    inside = !empty;
                } else if inside && t == "font" {
                    found.add(a.get("typeface").map_or("", |s| s), true);
                }
            }
            Node::Close(t) if t == "embeddedFont" => inside = false,
            _ => {}
        })?;
    }
    Ok(found.done("PowerPoint presentation"))
}

const GENERIC: &[&str] = &[
    "serif", "sans-serif", "monospace", "cursive", "fantasy", "system-ui", "ui-serif", "ui-sans-serif",
    "ui-monospace", "ui-rounded", "math", "emoji", "inherit", "initial", "unset", "revert",
];

/// The first real family in a CSS list. The rest are fallbacks.
fn first_family(list: &str) -> Option<String> {
    let mut out = String::new();
    let mut quote = None;
    for c in list.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (None, '"' | '\'') => quote = Some(c),
            (None, ',') => break,
            (None, '!') => break,
            _ => out.push(c),
        }
    }
    let out = out.trim().to_string();
    (!out.is_empty() && !GENERIC.contains(&out.to_lowercase().as_str())).then_some(out)
}

fn css(text: &str, found: &mut Found) {
    let mut rest = text;
    // `@font-face` blocks that carry data hold the font themselves.
    let mut own = HashSet::new();
    while let Some(at) = rest.find("@font-face") {
        let block = &rest[at..];
        let end = block.find('}').unwrap_or(block.len());
        let body = &block[..end];
        if let Some(f) = declaration(body, "font-family").and_then(|v| first_family(&v)) {
            if body.contains("data:") {
                found.add(&f, true);
            }
            own.insert(f);
        }
        rest = &block[end..];
    }
    let mut rest = text;
    while let Some(at) = rest.find("font") {
        rest = &rest[at..];
        for key in ["font-family", "font"] {
            if let Some(v) = declaration(rest, key).filter(|_| {
                rest.strip_prefix(key).is_some_and(|r| r.trim_start().starts_with(':'))
            }) {
                let v = if key == "font" { shorthand(&v) } else { Some(v) };
                if let Some(f) = v.and_then(|v| first_family(&v)) {
                    found.add(&f, false);
                }
                break;
            }
        }
        rest = &rest[4..];
    }
}

/// The value after `key:`, up to the end of the declaration.
fn declaration(text: &str, key: &str) -> Option<String> {
    let at = text.find(key)?;
    let v = text[at + key.len()..].trim_start().strip_prefix(':')?;
    let mut quote = None;
    let end = v
        .char_indices()
        .find(|(_, c)| {
            match (quote, c) {
                (Some(q), c) if *c == q => quote = None,
                (None, '"' | '\'') => quote = Some(*c),
                (None, ';' | '}') => return true,
                _ => {}
            }
            false
        })
        .map_or(v.len(), |(i, _)| i);
    Some(v[..end].trim().to_string())
}

/// `font: italic 700 12px/1.4 "Name", serif` names its family after the size.
fn shorthand(v: &str) -> Option<String> {
    let mut at = 0;
    for w in v.split_inclusive(char::is_whitespace) {
        at += w.len();
        let w = w.trim();
        let sized = w.starts_with(|c: char| c.is_ascii_digit() || c == '.')
            && (w.contains(|c: char| c.is_ascii_alphabetic()) || w.contains('%'));
        if sized {
            return Some(v[at..].to_string());
        }
    }
    None
}

fn svg(xml: &str) -> Result<DocFonts, String> {
    let mut found = Found::default();
    let mut style = false;
    let mut last: Option<String> = None;
    walk(xml, |n| match n {
        Node::Open(t, a, empty) => {
            style = t == "style" && !empty;
            if let Some(f) = a.get("font-family").and_then(|f| first_family(f)) {
                found.add(&f, false);
                last = Some(f);
            }
            if let Some(s) = a.get("style") {
                css(s, &mut found);
            }
        }
        Node::Text(t) if style => css(t, &mut found),
        Node::Text(t) if !t.trim().is_empty() => {
            if let Some(n) = last.as_ref().and_then(|f| found.0.get_mut(f)) {
                n.add_words(t);
            }
        }
        Node::Close(t) if t == "style" => style = false,
        _ => {}
    })
    .map_err(|_| "The SVG is damaged and cannot be read.")?;
    Ok(found.done("SVG picture"))
}

/// Letters and digits only, so “Inter-Bold” in a PDF meets “Inter Bold” in a font.
pub fn key(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn pack(parts: &[(&str, &str)]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (n, b) in parts {
            z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b.as_bytes()).unwrap();
        }
        z.finish().unwrap().into_inner()
    }
    fn names(d: &DocFonts) -> Vec<(&str, bool)> {
        d.needs.iter().map(|n| (n.name.as_str(), n.embedded)).collect()
    }

    #[test]
    fn docx_follows_styles_and_theme() {
        let d = pack(&[
            ("word/document.xml", r#"<w:document><w:p><w:pPr><w:pStyle w:val="Title"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Lora" w:cs="Arial"/></w:rPr><w:t>Hi</w:t></w:r></w:p></w:document>"#),
            ("word/styles.xml", r#"<w:styles><w:docDefaults><w:rFonts w:asciiTheme="minorHAnsi" w:eastAsia="SimSun"/></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"/><w:style w:type="paragraph" w:styleId="Title"><w:basedOn w:val="Normal"/><w:rPr><w:rFonts w:ascii="Playfair Display"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Unused"><w:rPr><w:rFonts w:ascii="Never Used"/></w:rPr></w:style></w:styles>"#),
            ("word/theme/theme1.xml", r#"<a:theme><a:majorFont><a:latin typeface="Aptos Display"/></a:majorFont><a:minorFont><a:latin typeface="Aptos"/></a:minorFont></a:theme>"#),
            ("word/fontTable.xml", r#"<w:fonts><w:font w:name="Lora"><w:embedRegular r:id="x"/></w:font><w:font w:name="Never Used"/></w:fonts>"#),
        ]);
        assert_eq!(names(&scan(&d).unwrap()), [("Aptos", false), ("Lora", true), ("Playfair Display", false)]);
    }

    #[test]
    fn pptx_theme_and_slides() {
        let d = pack(&[
            ("ppt/presentation.xml", r#"<p:presentation><p:embeddedFontLst><p:embeddedFont><p:font typeface="Oswald"/></p:embeddedFont></p:embeddedFontLst></p:presentation>"#),
            ("ppt/theme/theme1.xml", r#"<a:theme><a:majorFont><a:latin typeface="Oswald"/></a:majorFont><a:minorFont><a:latin typeface="Karla"/></a:minorFont></a:theme>"#),
            ("ppt/slides/slide1.xml", r#"<p:sld><a:latin typeface="+mj-lt"/><a:latin typeface="Space &amp; Time"/></p:sld>"#),
        ]);
        assert_eq!(names(&scan(&d).unwrap()), [("Karla", false), ("Oswald", true), ("Space & Time", false)]);
    }

    #[test]
    fn svg_attributes_styles_and_fallbacks() {
        let d = br#"<svg xmlns="http://www.w3.org/2000/svg"><style>@font-face{font-family:Mine;src:url(data:font/woff2;base64,AA)} .a{font-family:"Work Sans",Arial} .b{font:italic 700 12px/1.4 'Fira Code', monospace}</style><text font-family="Lobster, cursive" style="font-family: sans-serif">x</text></svg>"#;
        assert_eq!(names(&scan(d).unwrap()), [("Fira Code", false), ("Lobster", false), ("Mine", true), ("Work Sans", false)]);
    }

    #[test]
    fn rejects_junk_plainly() {
        for junk in [&b""[..], b"hello", b"PK\x03\x04nope", b"%PDF-1.7 nope", &[0xD0, 0xCF, 0x11, 0xE0, 0]] {
            assert!(scan(junk).is_err());
        }
    }
}
