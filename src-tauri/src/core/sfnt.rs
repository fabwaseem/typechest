// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! The font file container: OTF, TTF, TTC, WOFF and WOFF2. Every read is bounds checked,
//! because these files come from anywhere.
use serde::{Deserialize, Serialize};

pub const MAX_FILE: u64 = 256 * 1024 * 1024;
/// WOFF headers state their unpacked size, and a damaged one can state anything.
const MAX_UNPACKED: u32 = 512 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Ttf,
    Otf,
    Ttc,
    Woff,
    Woff2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Works, but something in the file is not as it should be.
    Flawed,
    /// Not safe to hand to Windows.
    Damaged,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Problem {
    pub severity: Severity,
    pub text: String,
}

impl Problem {
    pub fn damaged(text: impl Into<String>) -> Self {
        Self {
            severity: Severity::Damaged,
            text: text.into(),
        }
    }
    pub fn flawed(text: impl Into<String>) -> Self {
        Self {
            severity: Severity::Flawed,
            text: text.into(),
        }
    }
}

pub fn u16_at(d: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(
        d.get(at..at.checked_add(2)?)?.try_into().ok()?,
    ))
}
pub fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(
        d.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}

pub fn sniff(d: &[u8]) -> Option<Format> {
    match d.get(..4)? {
        [0, 1, 0, 0] | b"true" => Some(Format::Ttf),
        b"OTTO" => Some(Format::Otf),
        b"ttcf" => Some(Format::Ttc),
        b"wOFF" => Some(Format::Woff),
        b"wOF2" => Some(Format::Woff2),
        _ => None,
    }
}

/// Unpacks web fonts to plain OpenType. Other formats pass through.
pub fn unpack(d: Vec<u8>) -> Result<(Format, Vec<u8>), String> {
    if d.is_empty() {
        return Err("The file is empty.".into());
    }
    let Some(format) = sniff(&d) else {
        return Err("This is not a font file. Its first bytes match no font format.".into());
    };
    if !matches!(format, Format::Woff | Format::Woff2) {
        return Ok((format, d));
    }
    if u32_at(&d, 8) != Some(d.len() as u32) {
        return Err("The web font is cut short or has extra data.".into());
    }
    if u32_at(&d, 16).is_none_or(|n| n > MAX_UNPACKED) {
        return Err("The web font claims an impossible size.".into());
    }
    let out = if format == Format::Woff {
        wuff::decompress_woff1(&d)
    } else {
        wuff::decompress_woff2(&d)
    };
    out.map(|o| (format, o))
        .map_err(|_| "The compressed font data cannot be unpacked.".into())
}

#[derive(Debug, Clone, Copy)]
pub struct Table {
    pub tag: [u8; 4],
    pub checksum: u32,
    pub offset: usize,
    pub len: usize,
}

/// Offsets of each font's table directory.
pub fn directories(d: &[u8]) -> Result<Vec<usize>, String> {
    if d.get(..4) != Some(b"ttcf") {
        return Ok(vec![0]);
    }
    let n = u32_at(d, 8).ok_or("The collection header is cut short.")?;
    if n == 0 || n > 512 {
        return Err("The collection header lists an impossible number of fonts.".into());
    }
    (0..n as usize)
        .map(|i| {
            u32_at(d, 12 + i * 4)
                .map(|o| o as usize)
                .ok_or_else(|| "The collection header is cut short.".to_string())
        })
        .collect()
}

/// The table list of one font. Tables that run past the end of the file are an error.
pub fn tables(d: &[u8], dir: usize) -> Result<Vec<Table>, String> {
    let n = u16_at(d, dir.saturating_add(4)).ok_or("The font header is cut short.")? as usize;
    if n == 0 || n > 256 {
        return Err("The font header lists an impossible number of tables.".into());
    }
    (0..n)
        .map(|i| {
            let at = dir + 12 + i * 16;
            let short = || "The table directory is cut short.".to_string();
            let tag: [u8; 4] = d
                .get(at..at + 4)
                .and_then(|t| t.try_into().ok())
                .ok_or_else(short)?;
            let checksum = u32_at(d, at + 4).ok_or_else(short)?;
            let offset = u32_at(d, at + 8).ok_or_else(short)? as usize;
            let len = u32_at(d, at + 12).ok_or_else(short)? as usize;
            if offset.checked_add(len).is_none_or(|end| end > d.len()) {
                return Err(format!(
                    "The file is cut short: its “{}” table runs past the end.",
                    tag_text(&tag)
                ));
            }
            Ok(Table {
                tag,
                checksum,
                offset,
                len,
            })
        })
        .collect()
}

pub fn tag_text(t: &[u8]) -> String {
    t.iter()
        .map(|&b| {
            if (0x20..0x7f).contains(&b) {
                b as char
            } else {
                '?'
            }
        })
        .collect::<String>()
        .trim_end()
        .to_string()
}

/// One font's tables, looked up by tag.
pub struct Face<'a> {
    pub data: &'a [u8],
    pub tables: Vec<Table>,
    pub version: [u8; 4],
}

impl<'a> Face<'a> {
    pub fn open(data: &'a [u8], index: u32) -> Result<Self, String> {
        let dir = *directories(data)?
            .get(index as usize)
            .ok_or("The collection has no font at that position.")?;
        let version = data
            .get(dir..dir.saturating_add(4))
            .and_then(|v| v.try_into().ok())
            .ok_or("The font header is cut short.")?;
        Ok(Self {
            data,
            tables: tables(data, dir)?,
            version,
        })
    }
    pub fn table(&self, tag: &[u8; 4]) -> Option<&'a [u8]> {
        let t = self.tables.iter().find(|t| &t.tag == tag)?;
        self.data.get(t.offset..t.offset + t.len)
    }
    pub fn has(&self, tag: &[u8; 4]) -> bool {
        self.tables.iter().any(|t| &t.tag == tag)
    }
}

pub fn checksum(d: &[u8]) -> u32 {
    d.chunks(4).fold(0u32, |sum, c| {
        let mut w = [0; 4];
        w[..c.len()].copy_from_slice(c);
        sum.wrapping_add(u32::from_be_bytes(w))
    })
}

fn table_checksum(tag: &[u8; 4], d: &[u8]) -> u32 {
    let sum = checksum(d);
    if tag == b"head" {
        // The whole-file adjustment is counted as zero.
        sum.wrapping_sub(u32_at(d, 8).unwrap_or(0))
    } else {
        sum
    }
}

/// Structural checks that Windows and design apps rely on.
pub fn check(f: &Face) -> Vec<Problem> {
    let mut out = Vec::new();
    for tag in [b"head", b"hhea", b"hmtx", b"maxp", b"cmap", b"name"] {
        if !f.has(tag) {
            out.push(Problem::damaged(format!(
                "The required “{}” table is missing.",
                tag_text(tag)
            )));
        }
    }
    let outlines = f.has(b"CFF ") || f.has(b"CFF2") || (f.has(b"glyf") && f.has(b"loca"));
    if !outlines && !f.has(b"CBDT") && !f.has(b"sbix") && !f.has(b"SVG ") {
        out.push(Problem::damaged("The font contains no letter shapes."));
    }
    for tag in [b"OS/2", b"post"] {
        if !f.has(tag) {
            out.push(Problem::flawed(format!(
                "The “{}” table is missing, so some apps may refuse this font.",
                tag_text(tag)
            )));
        }
    }
    let mut seen = std::collections::HashSet::new();
    if let Some(t) = f.tables.iter().find(|t| !seen.insert(t.tag)) {
        out.push(Problem::damaged(format!(
            "The “{}” table is listed twice.",
            tag_text(&t.tag)
        )));
    }
    if let Some(head) = f.table(b"head") {
        if head.len() < 54 || u32_at(head, 12) != Some(0x5F0F_3CF5) {
            out.push(Problem::damaged("The “head” table is damaged."));
        } else if !(16..=16384).contains(&u16_at(head, 18).unwrap_or(0)) {
            out.push(Problem::damaged("The font has an impossible design size."));
        }
    }
    let glyphs = f.table(b"maxp").and_then(|m| u16_at(m, 4)).unwrap_or(0) as usize;
    if f.has(b"maxp") && glyphs == 0 {
        out.push(Problem::damaged("The font says it has no glyphs."));
    }
    if let (Some(hhea), Some(hmtx)) = (f.table(b"hhea"), f.table(b"hmtx")) {
        let long = u16_at(hhea, 34).unwrap_or(0) as usize;
        let need = long * 4 + glyphs.saturating_sub(long) * 2;
        if long == 0 || long > glyphs || hmtx.len() < long * 4 {
            out.push(Problem::damaged("The letter widths are damaged."));
        } else if hmtx.len() < need {
            out.push(Problem::flawed("Some letter widths are missing."));
        }
    }
    if let (Some(loca), Some(glyf), Some(head)) =
        (f.table(b"loca"), f.table(b"glyf"), f.table(b"head"))
    {
        let long = u16_at(head, 50) == Some(1);
        let at = |i: usize| {
            if long {
                u32_at(loca, i * 4).map(|v| v as usize)
            } else {
                u16_at(loca, i * 2).map(|v| v as usize * 2)
            }
        };
        let mut last = 0;
        let ok = (0..=glyphs).all(|i| match at(i) {
            Some(v) if v >= last && v <= glyf.len() => {
                last = v;
                true
            }
            _ => false,
        });
        if !ok {
            out.push(Problem::damaged("The index of letter shapes is damaged."));
        }
    }
    let wrong: Vec<_> = f
        .tables
        .iter()
        .filter(|t| {
            f.data
                .get(t.offset..t.offset + t.len)
                .is_some_and(|d| table_checksum(&t.tag, d) != t.checksum)
        })
        .map(|t| tag_text(&t.tag))
        .collect();
    if !wrong.is_empty() {
        out.push(Problem::flawed(format!(
            "Checksums do not match in: {}. The file was edited or damaged after it was made.",
            wrong.join(", ")
        )));
    }
    out
}

/// Writes tables as one plain font file with correct checksums.
pub fn build(version: [u8; 4], tables: &[([u8; 4], Vec<u8>)]) -> Vec<u8> {
    let mut sorted: Vec<_> = tables.iter().collect();
    sorted.sort_by_key(|t| t.0);
    let n = sorted.len() as u16;
    let log = 15 - n.max(1).leading_zeros() as u16;
    let range = 16u16 << log;
    let mut out = Vec::new();
    out.extend(version);
    for v in [n, range, log, (n * 16).saturating_sub(range)] {
        out.extend(v.to_be_bytes());
    }
    let mut at = 12 + sorted.len() * 16;
    let mut body = Vec::new();
    let mut head = None;
    for (tag, data) in sorted {
        let mut data = data.clone();
        if tag == b"head" && data.len() >= 12 {
            data[8..12].fill(0);
            head = Some(at + 8);
        }
        out.extend(tag);
        out.extend(checksum(&data).to_be_bytes());
        out.extend((at as u32).to_be_bytes());
        out.extend((data.len() as u32).to_be_bytes());
        let padded = data.len().next_multiple_of(4);
        data.resize(padded, 0);
        at += padded;
        body.extend(data);
    }
    out.extend(body);
    if let Some(h) = head {
        let adjust = 0xB1B0_AFBAu32.wrapping_sub(checksum(&out));
        out[h..h + 4].copy_from_slice(&adjust.to_be_bytes());
    }
    out
}

/// One font as a plain, standalone OpenType file. Table contents are copied unchanged.
pub fn standalone(d: Vec<u8>, index: u32) -> Result<Vec<u8>, String> {
    let (format, d) = unpack(d)?;
    if format != Format::Ttc {
        return if index == 0 {
            Ok(d)
        } else {
            Err("The file has only one font.".into())
        };
    }
    rebuild(&d, index)
}

/// Copies the tables into a new file. This corrects checksums, order and padding only.
pub fn rebuild(d: &[u8], index: u32) -> Result<Vec<u8>, String> {
    let f = Face::open(d, index)?;
    let tables: Vec<_> = f
        .tables
        .iter()
        // A signature covers the original file, so it cannot apply to the copy.
        .filter(|t| &t.tag != b"DSIG")
        .filter_map(|t| {
            Some((
                t.tag,
                f.data.get(t.offset..t.offset + t.len)?.to_vec(),
            ))
        })
        .collect();
    Ok(build(f.version, &tables))
}

/// Packs fonts into one collection. Used to make test files.
pub fn collection(fonts: &[Vec<u8>]) -> Vec<u8> {
    let header = 12 + fonts.len() * 4;
    let mut out = Vec::from(*b"ttcf\0\x01\0\0");
    out.extend((fonts.len() as u32).to_be_bytes());
    let mut base = header;
    for f in fonts {
        out.extend((base as u32).to_be_bytes());
        base += f.len().next_multiple_of(4);
    }
    for f in fonts {
        let start = out.len() as u32;
        let mut f = f.clone();
        let n = u16_at(&f, 4).unwrap_or(0) as usize;
        for i in 0..n {
            let at = 12 + i * 16 + 8;
            if let Some(o) = u32_at(&f, at) {
                f[at..at + 4].copy_from_slice(&(o + start).to_be_bytes());
            }
        }
        f.resize(f.len().next_multiple_of(4), 0);
        out.extend(f);
    }
    out
}

/// Feature tags from `GSUB` and `GPOS`, sorted and without repeats.
pub fn features(f: &Face) -> Vec<String> {
    let mut out = std::collections::BTreeSet::new();
    for tag in [b"GSUB", b"GPOS"] {
        let Some(t) = f.table(tag) else { continue };
        let Some(list) = u16_at(t, 6).map(usize::from).filter(|&o| o > 0) else {
            continue;
        };
        for i in 0..u16_at(t, list).unwrap_or(0) as usize {
            if let Some(tag) = t.get(list + 2 + i * 6..list + 6 + i * 6) {
                out.insert(tag_text(tag));
            }
        }
    }
    out.into_iter().filter(|t| t.len() == 4).collect()
}
