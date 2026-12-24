// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Reads the fonts of a PDF: the words set in each, the width of every letter, and the
//! letter shapes in the embedded subset. Those shapes identify a font even when only a
//! proof was sent.
use super::alike::{Letter, svg};
use super::docs::{DocFonts, Need};
use super::{meta, sfnt, shape};
use lopdf::content::Content;
use lopdf::{Dictionary, Document, Object, ObjectId, Stream};
use skrifa::font::Font;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

const MAX_PAGES: usize = 80;
const MAX_STEPS: usize = 1_500_000;
const MAX_PROGRAM: usize = 32 * 1024 * 1024;
const MAX_CONTENT: usize = 48 * 1024 * 1024;

/// Letter names used by simple encodings, beyond the ones that are the letter itself.
const NAMES: &[(&str, char)] = &[
    ("space", ' '), ("exclam", '!'), ("quotedbl", '"'), ("numbersign", '#'), ("dollar", '$'), ("percent", '%'),
    ("ampersand", '&'), ("quotesingle", '\''), ("quoteright", '’'), ("quoteleft", '‘'), ("parenleft", '('),
    ("parenright", ')'), ("asterisk", '*'), ("plus", '+'), ("comma", ','), ("hyphen", '-'), ("period", '.'),
    ("slash", '/'), ("zero", '0'), ("one", '1'), ("two", '2'), ("three", '3'), ("four", '4'), ("five", '5'),
    ("six", '6'), ("seven", '7'), ("eight", '8'), ("nine", '9'), ("colon", ':'), ("semicolon", ';'), ("less", '<'),
    ("equal", '='), ("greater", '>'), ("question", '?'), ("at", '@'), ("bracketleft", '['), ("backslash", '\\'),
    ("bracketright", ']'), ("underscore", '_'), ("braceleft", '{'), ("bar", '|'), ("braceright", '}'),
    ("quotedblleft", '“'), ("quotedblright", '”'), ("endash", '–'), ("emdash", '—'), ("bullet", '•'),
    ("ellipsis", '…'), ("fi", 'ﬁ'), ("fl", 'ﬂ'), ("eacute", 'é'), ("egrave", 'è'), ("agrave", 'à'), ("aacute", 'á'),
    ("adieresis", 'ä'), ("odieresis", 'ö'), ("udieresis", 'ü'), ("germandbls", 'ß'), ("ccedilla", 'ç'),
    ("ntilde", 'ñ'), ("oacute", 'ó'), ("iacute", 'í'), ("uacute", 'ú'), ("aring", 'å'), ("oslash", 'ø'), ("ae", 'æ'),
    ("copyright", '©'), ("registered", '®'), ("trademark", '™'), ("Euro", '€'), ("sterling", '£'), ("degree", '°'),
];
/// Windows Latin 1 from 0x80 to 0x9F. The rest equals Unicode.
const WIN: &str = "€\u{0}‚ƒ„…†‡ˆ‰Š‹Œ\u{0}Ž\u{0}\u{0}‘’“”•–—˜™š›œ\u{0}žŸ";

fn named(name: &str) -> Option<char> {
    let mut c = name.chars();
    if let (Some(x), None) = (c.next(), c.next()) {
        return x.is_ascii_alphabetic().then_some(x);
    }
    let hex = name.strip_prefix("uni").and_then(|h| h.get(..4)).or_else(|| name.strip_prefix('u'));
    NAMES
        .iter()
        .find(|n| n.0 == name)
        .map(|n| n.1)
        .or_else(|| hex.and_then(|h| u32::from_str_radix(h, 16).ok()).and_then(char::from_u32))
}

fn win(code: u8) -> Option<char> {
    match code {
        0x20..=0x7E | 0xA0..=0xFF => Some(code as char),
        0x80..=0x9F => WIN.chars().nth(usize::from(code - 0x80)).filter(|c| *c != '\0'),
        _ => None,
    }
}

fn number(o: &Object) -> Option<f32> {
    match o {
        Object::Integer(i) => Some(*i as f32),
        Object::Real(r) => Some(*r as f32),
        _ => None,
    }
}

struct Pdf(Document);
impl Pdf {
    fn see<'a>(&'a self, o: &'a Object) -> Option<&'a Object> {
        self.0.dereference(o).ok().map(|r| r.1)
    }
    fn get<'a>(&'a self, d: &'a Dictionary, key: &[u8]) -> Option<&'a Object> {
        self.see(d.get(key).ok()?)
    }
    fn dict<'a>(&'a self, d: &'a Dictionary, key: &[u8]) -> Option<&'a Dictionary> {
        match self.get(d, key)? {
            Object::Dictionary(d) => Some(d),
            Object::Stream(s) => Some(&s.dict),
            _ => None,
        }
    }
    fn name(&self, d: &Dictionary, key: &[u8]) -> String {
        self.get(d, key)
            .and_then(|o| o.as_name().ok())
            .map(|n| String::from_utf8_lossy(n).into_owned())
            .unwrap_or_default()
    }
}

fn unpacked(s: &Stream, limit: usize) -> Option<Vec<u8>> {
    if s.dict.has(b"Filter") { s.decompressed_content_with_limit(limit).ok() } else { Some(s.content.clone()) }
}

/// `<0048> <0048>` pairs and ranges of a ToUnicode table.
fn cmap(text: &[u8]) -> HashMap<u32, char> {
    let text = String::from_utf8_lossy(text);
    let mut out = HashMap::new();
    let hex = |s: &str| u32::from_str_radix(&s.split_whitespace().collect::<String>(), 16).ok();
    // Ligatures map to several letters. The first is not the glyph's shape, so they are skipped.
    let one = |s: &str| {
        let s: String = s.split_whitespace().collect();
        (s.len() <= 4).then(|| hex(&s)).flatten().and_then(char::from_u32)
    };
    for (open, close, wide) in [("beginbfchar", "endbfchar", false), ("beginbfrange", "endbfrange", true)] {
        let mut rest = &text[..];
        while let Some(a) = rest.find(open) {
            let body = &rest[a + open.len()..];
            let end = body.find(close).unwrap_or(body.len());
            let mut tokens = body[..end].split('<').skip(1).map(|t| {
                let (h, tail) = t.split_once('>').unwrap_or((t, ""));
                (h, tail.contains('['), tail.contains(']'))
            });
            while out.len() < 70_000 {
                let (Some(from), Some(to)) = (tokens.next(), tokens.next()) else { break };
                if !wide {
                    if let (Some(a), Some(c)) = (hex(from.0), one(to.0)) {
                        out.insert(a, c);
                    }
                    continue;
                }
                let (Some(a), Some(b)) = (hex(from.0), hex(to.0)) else { break };
                if to.1 {
                    for code in a..=b.min(a.saturating_add(65_535)) {
                        let Some(t) = tokens.next() else { break };
                        if let Some(c) = one(t.0) {
                            out.insert(code, c);
                        }
                        if t.2 {
                            break;
                        }
                    }
                } else if let Some(t) = tokens.next()
                    && let Some(c) = one(t.0)
                {
                    for code in a..=b.min(a.saturating_add(65_535)) {
                        if let Some(c) = char::from_u32(c as u32 + (code - a)) {
                            out.insert(code, c);
                        }
                    }
                }
            }
            rest = &body[end..];
        }
    }
    out
}

/// Reads the parts of a bare CFF font that say which letter sits where.
struct Cff {
    /// Character id of every glyph.
    ids: Vec<u16>,
    cid: bool,
}

fn index(d: &[u8], at: usize) -> Option<(Vec<(usize, usize)>, usize)> {
    let n = usize::from(sfnt::u16_at(d, at)?);
    if n == 0 {
        return Some((vec![], at + 2));
    }
    let size = usize::from(*d.get(at + 2)?);
    if !(1..=4).contains(&size) {
        return None;
    }
    let off = |i: usize| -> Option<usize> {
        let s = at + 3 + i * size;
        Some(d.get(s..s + size)?.iter().fold(0usize, |a, b| a << 8 | usize::from(*b)))
    };
    let base = at + 3 + (n + 1) * size - 1;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        out.push((base + off(i)?, base + off(i + 1)?));
    }
    Some((out, base + off(n)?))
}

fn cff(d: &[u8]) -> Option<Cff> {
    let (_, at) = index(d, usize::from(*d.get(2)?))?;
    let (tops, _) = index(d, at)?;
    let top = d.get(tops.first()?.0..tops.first()?.1)?;
    let (mut i, mut stack, mut keys) = (0, Vec::<i32>::new(), HashMap::new());
    while let Some(&b) = top.get(i) {
        i += 1;
        match b {
            0..=21 => {
                let key = if b == 12 {
                    i += 1;
                    1200 + u16::from(*top.get(i - 1)?)
                } else {
                    u16::from(b)
                };
                keys.insert(key, std::mem::take(&mut stack));
            }
            28 => {
                stack.push(i32::from(sfnt::u16_at(top, i)? as i16));
                i += 2;
            }
            29 => {
                stack.push(sfnt::u32_at(top, i)? as i32);
                i += 4;
            }
            30 => {
                while top.get(i).is_some_and(|b| b & 15 != 15) {
                    i += 1;
                }
                i += 1;
                stack.push(0);
            }
            32..=246 => stack.push(i32::from(b) - 139),
            247..=250 => {
                stack.push((i32::from(b) - 247) * 256 + i32::from(*top.get(i)?) + 108);
                i += 1;
            }
            251..=254 => {
                stack.push(-(i32::from(b) - 251) * 256 - i32::from(*top.get(i)?) - 108);
                i += 1;
            }
            _ => {}
        }
    }
    let glyphs = index(d, usize::try_from(*keys.get(&17)?.last()?).ok()?)?.0.len();
    let cid = keys.contains_key(&1230);
    let mut ids = vec![0u16];
    let at = keys.get(&15).and_then(|v| v.last().copied()).unwrap_or(0);
    if at <= 2 {
        // The three built-in lists all begin with the plain letters.
        ids.extend((1..glyphs.min(230)).map(|i| i as u16));
        return Some(Cff { ids, cid });
    }
    let mut p = usize::try_from(at).ok()?;
    let kind = *d.get(p)?;
    p += 1;
    while ids.len() < glyphs {
        let first = sfnt::u16_at(d, p)?;
        p += 2;
        let left = match kind {
            0 => 0,
            1 => {
                p += 1;
                u16::from(*d.get(p - 1)?)
            }
            2 => {
                p += 2;
                sfnt::u16_at(d, p - 2)?
            }
            _ => return None,
        };
        for k in 0..=left {
            if ids.len() < glyphs {
                ids.push(first.checked_add(k)?);
            }
        }
    }
    Some(Cff { ids, cid })
}

/// Adds the tables a bare CFF font lacks, so the usual reader can draw it.
fn wrap_cff(d: Vec<u8>, glyphs: usize) -> Vec<u8> {
    let n = glyphs.min(65_535) as u16;
    let mut head = vec![0u8; 54];
    head[..4].copy_from_slice(&[0, 1, 0, 0]);
    head[12..16].copy_from_slice(&0x5F0F_3CF5u32.to_be_bytes());
    head[18..20].copy_from_slice(&1000u16.to_be_bytes());
    let mut maxp = vec![0, 0, 0x50, 0];
    maxp.extend(n.to_be_bytes());
    let mut hhea = vec![0u8; 36];
    hhea[..4].copy_from_slice(&[0, 1, 0, 0]);
    hhea[34..36].copy_from_slice(&1u16.to_be_bytes());
    let mut hmtx = vec![0u8; 4];
    hmtx.resize(4 + usize::from(n.saturating_sub(1)) * 2, 0);
    sfnt::build(*b"OTTO", &[(*b"CFF ", d), (*b"head", head), (*b"hhea", hhea), (*b"hmtx", hmtx), (*b"maxp", maxp)])
}

struct Program {
    font: Font,
    cff: Option<Cff>,
}

struct PdfFont {
    name: String,
    wide: bool,
    embedded: bool,
    uni: HashMap<u32, char>,
    widths: HashMap<u32, f32>,
    default: f32,
    /// For composite fonts with a stream that maps ids to glyphs.
    gids: Option<Vec<u8>>,
    program: Option<Program>,
    fixed: bool,
    weight: Option<u16>,
    italic: bool,
}

/// Subsets carry six capitals and a plus sign.
fn plain(mut name: String) -> String {
    if name.len() > 7 && name.as_bytes()[6] == b'+' && name.as_bytes()[..6].iter().all(u8::is_ascii_uppercase) {
        name.drain(..7);
    }
    name
}

impl Pdf {
    fn program(&self, d: &Dictionary) -> Option<Program> {
        let stream = |k: &[u8]| match self.get(d, k)? {
            Object::Stream(s) => unpacked(s, MAX_PROGRAM),
            _ => None,
        };
        let open = |b: Vec<u8>| meta::open(&Arc::new(b), 0).ok();
        if let Some(b) = stream(b"FontFile2") {
            return Some(Program { font: open(b)?, cff: None });
        }
        let b = stream(b"FontFile3")?;
        if b.starts_with(b"OTTO") || b.starts_with(&[0, 1, 0, 0]) {
            let inner = sfnt::Face::open(&b, 0).ok().and_then(|f| f.table(b"CFF ").and_then(cff));
            return Some(Program { font: open(b)?, cff: inner });
        }
        let map = cff(&b)?;
        let n = map.ids.len();
        Some(Program { font: open(wrap_cff(b, n))?, cff: Some(map) })
    }

    fn font(&self, d: &Dictionary) -> Option<PdfFont> {
        let subtype = self.name(d, b"Subtype");
        // Type 3 fonts are drawings with no name.
        if subtype == "Type3" || subtype.starts_with("CIDFont") {
            return None;
        }
        let mut name = plain(self.name(d, b"BaseFont"));
        let wide = subtype == "Type0";
        let inner = if wide {
            for tail in ["-Identity-H", "-Identity-V"] {
                name = name.strip_suffix(tail).map(str::to_string).unwrap_or(name);
            }
            let list = self.get(d, b"DescendantFonts")?.as_array().ok()?;
            self.see(list.first()?)?.as_dict().ok()?
        } else {
            d
        };
        if name.is_empty() {
            return None;
        }
        let about = self.dict(inner, b"FontDescriptor");
        let mut uni = match self.get(d, b"ToUnicode") {
            Some(Object::Stream(s)) => unpacked(s, MAX_PROGRAM).map(|b| cmap(&b)).unwrap_or_default(),
            _ => HashMap::new(),
        };
        let mut widths = HashMap::new();
        let mut default = 0.0;
        if wide {
            default = self.get(inner, b"DW").and_then(number).unwrap_or(1000.0) / 1000.0;
            let list: Vec<&Object> = self
                .get(inner, b"W")
                .and_then(|o| o.as_array().ok())
                .map(|a| a.iter().filter_map(|o| self.see(o)).collect())
                .unwrap_or_default();
            let mut i = 0;
            while i + 1 < list.len() && widths.len() < 70_000 {
                let Some(from) = number(list[i]).map(|v| v as u32) else { break };
                if let Object::Array(a) = list[i + 1] {
                    for (k, w) in a.iter().enumerate() {
                        if let Some(w) = self.see(w).and_then(number) {
                            widths.insert(from + k as u32, w / 1000.0);
                        }
                    }
                    i += 2;
                } else {
                    let (Some(to), Some(w)) = (number(list[i + 1]), list.get(i + 2).and_then(|o| number(o))) else { break };
                    for c in from..=(to as u32).min(from.saturating_add(65_535)) {
                        widths.insert(c, w / 1000.0);
                    }
                    i += 3;
                }
            }
        } else {
            let first = self.get(d, b"FirstChar").and_then(number).unwrap_or(0.0) as u32;
            if let Some(a) = self.get(d, b"Widths").and_then(|o| o.as_array().ok()) {
                for (k, w) in a.iter().take(256).enumerate() {
                    if let Some(w) = self.see(w).and_then(number) {
                        widths.insert(first + k as u32, w / 1000.0);
                    }
                }
            }
            let mut names = HashMap::new();
            if let Some(Object::Dictionary(e)) = self.get(d, b"Encoding")
                && let Some(a) = self.get(e, b"Differences").and_then(|o| o.as_array().ok())
            {
                let mut at = 0u32;
                for o in a {
                    match o {
                        Object::Integer(i) => at = *i as u32,
                        Object::Name(n) => {
                            names.insert(at, named(&String::from_utf8_lossy(n)));
                            at += 1;
                        }
                        _ => {}
                    }
                }
            }
            for code in 0..=255u8 {
                let c = names.get(&u32::from(code)).copied().unwrap_or_else(|| win(code));
                if let (Some(c), false) = (c, uni.contains_key(&u32::from(code))) {
                    uni.insert(u32::from(code), c);
                }
            }
        }
        let flags = about.and_then(|a| self.get(a, b"Flags")).and_then(number).unwrap_or(0.0) as u32;
        let slant = about.and_then(|a| self.get(a, b"ItalicAngle")).and_then(number).unwrap_or(0.0);
        Some(PdfFont {
            embedded: about.is_some_and(|a| [&b"FontFile"[..], b"FontFile2", b"FontFile3"].iter().any(|k| a.has(k))),
            program: about.and_then(|a| self.program(a)),
            gids: match self.get(inner, b"CIDToGIDMap") {
                Some(Object::Stream(s)) => unpacked(s, 1 << 18),
                _ => None,
            },
            weight: about.and_then(|a| self.get(a, b"FontWeight")).and_then(number).map(|w| w as u16),
            italic: flags & 64 != 0 || slant != 0.0,
            fixed: flags & 1 != 0,
            name,
            wide,
            uni,
            widths,
            default,
        })
    }
}

impl PdfFont {
    fn width(&self, code: u32) -> f32 {
        self.widths.get(&code).copied().unwrap_or(self.default)
    }
    /// The glyph a code draws.
    fn glyph(&self, code: u32, c: char) -> Option<u32> {
        let p = self.program.as_ref()?;
        if let Some(map) = &p.cff {
            if self.wide && map.cid {
                return map.ids.iter().position(|i| u32::from(*i) == code).map(|g| g as u32);
            }
            if self.wide {
                return Some(code);
            }
            // Ids 1 to 95 are the characters from space to tilde, in order.
            let id = u32::from(c).checked_sub(0x1F).filter(|i| (1..=95).contains(i))?;
            return map.ids.iter().position(|i| u32::from(*i) == id).map(|g| g as u32);
        }
        if self.wide {
            return Some(match &self.gids {
                Some(m) => u32::from(sfnt::u16_at(m, code as usize * 2)?),
                None => code,
            });
        }
        let map = p.font.charmap();
        [u32::from(c), 0xF000 + code, code]
            .into_iter()
            .find_map(|u| map.map_unicode(u).map(|g| g.to_u32()).filter(|g| *g != 0))
    }
}

#[derive(Default)]
struct Used {
    words: String,
    /// How often each code was shown.
    codes: BTreeMap<u32, u32>,
}

struct Walk<'a> {
    pdf: &'a Pdf,
    fonts: HashMap<ObjectId, Option<PdfFont>>,
    loose: Vec<PdfFont>,
    used: HashMap<ObjectId, Used>,
    steps: usize,
    seen: HashSet<(ObjectId, usize)>,
}

impl<'a> Walk<'a> {
    fn page(&mut self, content: &[u8], resources: &[&'a Dictionary], depth: usize) {
        let Ok(content) = Content::decode(content) else { return };
        let find = |kind: &[u8], name: &[u8]| -> Option<&'a Object> {
            resources.iter().find_map(|r| self.pdf.dict(r, kind)?.get(name).ok())
        };
        let mut font: Option<ObjectId> = None;
        let (mut size, mut stack) = (1f32, Vec::new());
        // Where the line began, and where the last letter ended, in text units.
        let (mut line, mut end, mut lead) = ((0f32, 0f32), 0f32, 0f32);
        
        for op in &content.operations {
            self.steps += 1;
            if self.steps > MAX_STEPS {
                return;
            }
            let n = |i: usize| op.operands.get(i).and_then(number).unwrap_or(0.0);
            let mut moved = None;
            match op.operator.as_str() {
                "q" => stack.push((font, size)),
                "Q" => (font, size) = stack.pop().unwrap_or((font, size)),
                "BT" => {
                    line = (0.0, 0.0);
                    end = 0.0;
                    moved = Some((f32::MAX, f32::MAX));
                }
                "Tf" => {
                    size = n(1);
                    font = op.operands.first().and_then(|o| o.as_name().ok()).and_then(|name| match find(b"Font", name)? {
                        Object::Reference(id) => Some(*id),
                        // A font written in place has no number of its own, so it is listed only.
                        Object::Dictionary(d) => {
                            self.loose.extend(self.pdf.font(d));
                            None
                        }
                        _ => None,
                    });
                    if let Some(id) = font {
                        self.fonts.entry(id).or_insert_with(|| self.pdf.0.get_dictionary(id).ok().and_then(|d| self.pdf.font(d)));
                    }
                }
                "TL" => lead = n(0),
                "Td" | "TD" => {
                    if op.operator == "TD" {
                        lead = -n(1);
                    }
                    moved = Some((n(0), n(1)));
                    line = (line.0 + n(0), line.1 + n(1));
                }
                "T*" => {
                    moved = Some((0.0, -lead));
                    line.1 -= lead;
                }
                "Tm" => {
                    let scale = (n(0).hypot(n(1)).max(1e-6), n(2).hypot(n(3)).max(1e-6));
                    let to = (n(4) / scale.0, n(5) / scale.1);
                    moved = Some((to.0 - line.0, to.1 - line.1));
                    line = to;
                }
                "Do" if depth < 6 => {
                    if let Some(Object::Reference(id)) = op.operands.first().and_then(|o| o.as_name().ok()).and_then(|k| find(b"XObject", k))
                        && self.seen.insert((*id, depth))
                        && let Ok(Object::Stream(s)) = self.pdf.0.get_object(*id)
                        && self.pdf.name(&s.dict, b"Subtype") == "Form"
                        && let Some(body) = unpacked(s, MAX_CONTENT)
                    {
                        let mut own: Vec<&'a Dictionary> = self.pdf.dict(&s.dict, b"Resources").into_iter().collect();
                        own.extend(resources);
                        self.page(&body, &own, depth + 1);
                    }
                }
                "Tj" | "'" | "\"" | "TJ" => {
                    if op.operator == "'" || op.operator == "\"" {
                        line.1 -= lead;
                        self.gap(font, true);
                        end = line.0;
                    }
                    let Some(id) = font else { continue };
                    let one = std::slice::from_ref(op.operands.last().unwrap_or(&Object::Null));
                    let parts = match op.operands.first() {
                        Some(Object::Array(a)) => a.as_slice(),
                        _ => one,
                    };
                    for p in parts {
                        match p {
                            Object::String(b, _) => end += self.show(id, b) * size,
                            o => {
                                let k = number(o).unwrap_or(0.0) / 1000.0;
                                end -= k * size;
                                if k < -0.18 {
                                    self.gap(font, false);
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
            if let Some((_, dy)) = moved {
                let new = dy.abs() > size.abs() * 0.4;
                if new || line.0 > end + size.abs() * 0.12 || line.0 < end - size.abs() * 2.0 {
                    self.gap(font, new);
                }
                end = line.0;
            }
        }
    }

    fn gap(&mut self, font: Option<ObjectId>, _new: bool) {
        if let Some(u) = font.and_then(|f| self.used.get_mut(&f))
            && !u.words.is_empty()
            && !u.words.ends_with(' ')
        {
            u.words.push(' ');
        }
    }

    /// Counts the letters of one string and returns its width in ems.
    fn show(&mut self, id: ObjectId, bytes: &[u8]) -> f32 {
        let Some(Some(f)) = self.fonts.get(&id) else { return 0.0 };
        let u = self.used.entry(id).or_default();
        let mut wide = 0.0;
        for b in bytes.chunks(if f.wide { 2 } else { 1 }) {
            let code = b.iter().fold(0u32, |a, b| a << 8 | u32::from(*b));
            *u.codes.entry(code).or_default() += 1;
            wide += f.width(code);
            if u.words.len() < 6000
                && let Some(c) = f.uni.get(&code).filter(|c| !c.is_control())
            {
                u.words.push(*c);
            }
        }
        wide
    }
}

fn letters(f: &PdfFont, u: &Used) -> Vec<Letter> {
    let mut by: BTreeMap<char, Letter> = BTreeMap::new();
    for (code, n) in &u.codes {
        let Some(&c) = f.uni.get(code).filter(|c| !c.is_whitespace() && !c.is_control()) else { continue };
        let l = by.entry(c).or_insert_with(|| Letter { c, n: 0, adv: f.width(*code), path: String::new() });
        l.n += n;
        if l.path.is_empty()
            && let (Some(g), Some(p)) = (f.glyph(*code, c), &f.program)
        {
            let upem = f32::from(p.font.metrics().units_per_em).max(16.0);
            l.path = svg(&shape::outline(&p.font, g), 1.0 / upem);
        }
    }
    let mut out: Vec<Letter> = by.into_values().collect();
    out.sort_by_key(|l| std::cmp::Reverse(l.n));
    out.truncate(160);
    out
}

pub fn scan(bytes: &[u8]) -> Result<DocFonts, String> {
    let pdf = Pdf(Document::load_mem(bytes).map_err(|_| "The PDF is damaged or needs a password.".to_string())?);
    if pdf.0.is_encrypted() {
        return Err("The PDF needs a password. Save a copy without one, then scan that.".into());
    }
    let mut w =
        Walk { pdf: &pdf, fonts: HashMap::new(), loose: vec![], used: HashMap::new(), steps: 0, seen: HashSet::new() };
    for (_, id) in pdf.0.get_pages().into_iter().take(MAX_PAGES) {
        let Ok((own, up)) = pdf.0.get_page_resources(id) else { continue };
        let mut res: Vec<&Dictionary> = own.into_iter().collect();
        res.extend(up.iter().filter_map(|i| pdf.0.get_dictionary(*i).ok()));
        if let Ok(body) = pdf.0.get_page_content_with_limit(id, MAX_CONTENT) {
            w.page(&body, &res, 0);
        }
    }
    let mut found: BTreeMap<String, Need> = BTreeMap::new();
    let mut put = |f: &PdfFont, u: Option<&Used>| {
        let clean: String = f.name.chars().filter(|c| !c.is_control()).take(200).collect();
        let need = found.entry(clean.clone()).or_insert_with(|| Need::new(&clean));
        need.embedded |= f.embedded;
        need.weight = need.weight.or(f.weight);
        need.italic |= f.italic;
        need.fixed |= f.fixed;
        if let Some(u) = u {
            // The subset that shows the most letters tells the most.
            let l = letters(f, u);
            if l.len() > need.letters.len() {
                need.letters = l;
                need.set_words(&u.words);
            }
        }
    };
    for (id, f) in &w.fonts {
        if let Some(f) = f {
            put(f, w.used.get(id));
        }
    }
    for f in &w.loose {
        put(f, None);
    }
    // Fonts on later pages, in forms or in notes are still needed, even when their words were not read.
    for o in pdf.0.objects.values() {
        let d = match o {
            Object::Dictionary(d) => d,
            Object::Stream(s) => &s.dict,
            _ => continue,
        };
        if pdf.name(d, b"Type") == "Font" {
            let name = plain(pdf.name(d, b"BaseFont")).trim_end_matches("-Identity-H").to_string();
            if !found.contains_key(&name)
                && found.len() < 2000
                && let Some(f) = pdf.font(d)
            {
                let need = found.entry(f.name.clone()).or_insert_with(|| Need::new(&f.name));
                need.embedded |= f.embedded;
                need.italic |= f.italic;
            }
        }
    }
    let art = bytes.windows(13).any(|w| w == b"AIPrivateData");
    Ok(DocFonts {
        kind: if art { "Illustrator artwork" } else { "PDF" }.into(),
        needs: found.into_values().collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unicode_tables() {
        let m = cmap(b"2 beginbfchar <0003> <0020> <0024> <0041> endbfchar 2 beginbfrange <0044> <0046> <0061> <0050> <0051> [<0078> <0079>] endbfrange 1 beginbfchar <0009> <00660069> endbfchar");
        assert_eq!((m.get(&3), m.get(&0x24), m.get(&0x46)), (Some(&' '), Some(&'A'), Some(&'c')));
        assert_eq!((m.get(&0x51), m.get(&9)), (Some(&'y'), None));
    }

    #[test]
    fn names() {
        assert_eq!(plain("ABCDEF+Lora-Bold".into()), "Lora-Bold");
        assert_eq!((named("A"), named("seven"), named("uni00E9"), named("g123")), (Some('A'), Some('7'), Some('é'), None));
        assert_eq!((win(0x93), win(b'a')), (Some('“'), Some('a')));
    }
}
