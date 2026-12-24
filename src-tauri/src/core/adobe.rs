// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Fonts in InDesign and Photoshop files, read without either program.
use super::docs::{DocFonts, Found, Node, Package, walk};
use std::collections::{HashMap, HashSet};

#[derive(Default, Clone)]
struct Style {
    font: Option<String>,
    face: Option<String>,
    base: Option<String>,
}

/// Follows a style to the first font and the first face it or its parents name.
fn resolve(styles: &HashMap<String, Style>, id: &str) -> (Option<String>, Option<String>) {
    let (mut font, mut face) = (None, None);
    let (mut at, mut seen) = (Some(id.to_string()), HashSet::new());
    while let Some(s) = at.take().filter(|s| seen.insert(s.clone())) {
        let Some(x) = styles.get(&s) else { break };
        font = font.or_else(|| x.font.clone());
        face = face.or_else(|| x.face.clone());
        // Parents are written with or without their kind in front.
        at = x.base.clone().map(|b| {
            if styles.contains_key(&b) {
                return b;
            }
            let kind = s.split('/').next().unwrap_or("");
            let tail = b.rsplit("$ID/").next().unwrap_or(&b);
            format!("{kind}/$ID/{tail}")
        });
    }
    (font, face)
}

pub(super) fn idml(p: &mut Package) -> Result<DocFonts, String> {
    // Family and face to PostScript name.
    let mut names: HashMap<(String, String), (String, String)> = HashMap::new();
    if let Some(xml) = p.part("Resources/Fonts.xml")? {
        walk(&xml, |n| {
            if let Node::Open(t, a, _) = n
                && t == "Font"
            {
                let g = |k: &str| a.get(k).cloned().unwrap_or_default();
                names.insert((g("FontFamily"), g("FontStyleName")), (g("PostScriptName"), g("Version")));
            }
        })?;
    }
    let mut styles: HashMap<String, Style> = HashMap::new();
    if let Some(xml) = p.part("Resources/Styles.xml")? {
        let (mut now, mut key) = (None::<String>, "");
        walk(&xml, |n| match n {
            Node::Open(t, a, _) => match t.as_str() {
                "ParagraphStyle" | "CharacterStyle" => {
                    now = a.get("Self").cloned();
                    if let Some(id) = &now {
                        styles.insert(id.clone(), Style { face: a.get("FontStyle").cloned(), ..Style::default() });
                    }
                }
                "AppliedFont" => key = "font",
                "BasedOn" => key = "base",
                _ => key = "",
            },
            Node::Text(t) if !key.is_empty() && !t.trim().is_empty() => {
                if let Some(s) = now.as_ref().and_then(|n| styles.get_mut(n)) {
                    let v = Some(t.trim().to_string());
                    if key == "font" { s.font = v } else { s.base = v }
                }
            }
            Node::Close(t) => {
                key = "";
                if t == "ParagraphStyle" || t == "CharacterStyle" {
                    now = None;
                }
            }
            _ => {}
        })?;
    }
    // Words by paragraph style, character style, and anything set on the words themselves.
    type Key = (String, String, Option<String>, Option<String>);
    let mut words: HashMap<Key, String> = HashMap::new();
    for part in p.names("Stories/") {
        let Some(xml) = p.part(&part)? else { continue };
        let mut paras: Vec<(String, Option<String>, Option<String>)> = Vec::new();
        let mut chars: Vec<(String, Option<String>, Option<String>)> = Vec::new();
        let (mut text, mut font) = (false, false);
        walk(&xml, |n| match n {
            Node::Open(t, a, empty) => {
                let g = |k: &str| a.get(k).cloned();
                match t.as_str() {
                    "ParagraphStyleRange" if !empty => {
                        paras.push((g("AppliedParagraphStyle").unwrap_or_default(), None, g("FontStyle")));
                    }
                    "CharacterStyleRange" if !empty => {
                        chars.push((g("AppliedCharacterStyle").unwrap_or_default(), None, g("FontStyle")));
                    }
                    "Content" => text = !empty,
                    "AppliedFont" => font = !empty,
                    _ => {}
                }
            }
            Node::Text(t) if font => {
                if let Some(x) = chars.last_mut().or(paras.last_mut()) {
                    x.1 = Some(t.trim().to_string());
                }
            }
            Node::Text(t) if text && !t.trim().is_empty() => {
                let (p, c) = (paras.last().cloned().unwrap_or_default(), chars.last().cloned().unwrap_or_default());
                let w = words.entry((p.0, c.0, c.1.or(p.1), c.2.or(p.2))).or_default();
                if w.len() < 4000 {
                    w.push_str(t);
                    w.push(' ');
                }
            }
            Node::Close(t) => match t.as_str() {
                "ParagraphStyleRange" => drop(paras.pop()),
                "CharacterStyleRange" => drop(chars.pop()),
                "Content" => text = false,
                "AppliedFont" => font = false,
                _ => {}
            },
            _ => {}
        })?;
    }
    let mut found = Found::default();
    let mut all: Vec<_> = words.into_iter().collect();
    all.sort_by_key(|w| std::cmp::Reverse(w.1.len()));
    for ((para, chr, font, face), w) in all {
        let (pf, ps) = resolve(&styles, &para);
        let (cf, cs) = resolve(&styles, &chr);
        let (rf, rs) = resolve(&styles, "ParagraphStyle/$ID/[No paragraph style]");
        let Some(family) = font.or(cf).or(pf).or(rf) else { continue };
        let face = face.or(cs).or(ps).or(rs).unwrap_or_else(|| "Regular".into());
        let need = found.add(&format!("{family} {face}"), false);
        if let Some(n) = need {
            if let Some((ps, version)) = names.get(&(family, face)) {
                n.ps = Some(ps.clone()).filter(|p| !p.is_empty() && !p.starts_with("$ID"));
                n.version = version.trim_start_matches("Version ").split(';').next().unwrap_or("").to_string();
            }
            n.add_words(&w);
        }
    }
    Ok(found.done("InDesign document"))
}

/// The list a native InDesign file keeps for other programs. It names whole families, not
/// the faces in use, so that is what is reported.
pub fn indd(bytes: &[u8]) -> Result<DocFonts, String> {
    let find = |from: usize, what: &[u8]| {
        bytes.get(from..)?.windows(what.len()).position(|w| w == what).map(|p| p + from)
    };
    let mut last = None;
    let mut at = 0;
    // Older saves stay in the file. The last list is the current one.
    while let Some(a) = find(at, b"<xmpTPg:Fonts>") {
        let end = find(a, b"</xmpTPg:Fonts>").unwrap_or(a);
        if end > a && end - a < 4_000_000 {
            last = bytes.get(a..end);
        }
        at = a + 14;
    }
    let mut found = Found::default();
    if let Some(l) = last {
        let text = String::from_utf8_lossy(l);
        for part in text.split("<stFnt:fontFamily>").skip(1) {
            let raw = part.split('<').next().unwrap_or("");
            found.add(&quick_xml::escape::unescape(raw).unwrap_or(raw.into()), false);
        }
    }
    let d = found.done("InDesign document (INDD)");
    if d.needs.is_empty() {
        return Err("This InDesign file does not list its fonts. In InDesign, choose File, Save As, InDesign Markup (IDML), then add that.".into());
    }
    Ok(d)
}

/// `(þÿ…)`: UTF-16 text with a backslash before brackets and backslashes.
fn text16(d: &[u8]) -> Option<(String, usize)> {
    let mut i = d.iter().position(|b| *b == b'(')? + 1;
    if d.get(i..i + 2) != Some(&[0xFE, 0xFF]) {
        return None;
    }
    i += 2;
    let mut raw = Vec::new();
    while let Some(&b) = d.get(i) {
        match b {
            b')' => break,
            b'\\' => {
                i += 1;
                raw.push(*d.get(i)?);
            }
            b => raw.push(b),
        }
        i += 1;
        if raw.len() > 400_000 {
            break;
        }
    }
    let units: Vec<u16> = raw.as_chunks().0.iter().map(|c| u16::from_be_bytes(*c)).collect();
    Some((String::from_utf16_lossy(&units), i))
}

fn after<'a>(d: &'a [u8], what: &[u8]) -> Option<&'a [u8]> {
    d.windows(what.len()).position(|w| w == what).map(|p| &d[p + what.len()..])
}

/// Every text layer holds its words, its runs, and a list of fonts the runs point into.
pub fn psd(bytes: &[u8]) -> Result<DocFonts, String> {
    let mut found = Found::default();
    let mut rest = bytes;
    while let Some(d) = after(rest, b"/EngineDict") {
        let next = after(d, b"/EngineDict").map_or(d.len(), |n| d.len() - n.len());
        let block = &d[..next];
        rest = d;
        let split = block.windows(13).position(|w| w == b"/ResourceDict").unwrap_or(block.len());
        let (engine, resources) = block.split_at(split);
        let words = after(engine, b"/Text").and_then(text16).map(|t| t.0.replace('\r', " ")).unwrap_or_default();
        let mut names = Vec::new();
        if let Some(mut set) = after(resources, b"/FontSet") {
            // The list ends at its closing bracket on a line of its own.
            while let Some(n) = after(set, b"/Name") {
                let skipped = set.len() - n.len();
                if set[..skipped].windows(9).any(|w| w == b"/SuperScr") || names.len() > 500 {
                    break;
                }
                let Some((name, used)) = text16(n) else { break };
                names.push(name);
                set = &n[used.min(n.len())..];
                if after(set, b"/Name").is_none_or(|x| {
                    let gap = &set[..set.len() - x.len()];
                    gap.windows(1).filter(|w| w == b"]").count() > 0
                }) {
                    break;
                }
            }
        }
        let run = after(engine, b"/StyleRun").unwrap_or(engine);
        let mut used = HashSet::new();
        let mut at = run;
        while let Some(f) = after(at, b"/Font ") {
            let digits: String = f.iter().take_while(|b| b.is_ascii_digit()).map(|b| *b as char).collect();
            if let Ok(i) = digits.parse::<usize>() {
                used.insert(i);
            }
            at = f;
        }
        for i in used {
            if let Some(n) = names.get(i).filter(|n| n.as_str() != "AdobeInvisFont")
                && let Some(need) = found.add(n, false)
            {
                need.add_words(&words);
            }
        }
    }
    Ok(found.done("Photoshop picture"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn photoshop_text_layers() {
        let u = |s: &str| {
            let mut o = vec![b'(', 0xFE, 0xFF];
            for c in s.encode_utf16() {
                o.extend(c.to_be_bytes());
            }
            o.push(b')');
            o
        };
        let mut d = b"8BPS /EngineDict << /Editor << /Text ".to_vec();
        d.extend(u("Spring sale"));
        d.extend(b" >> /StyleRun << /StyleSheetData << /Font 1 /FontSize 12 >> >> >> /ResourceDict << /FontSet [ << /Name ");
        d.extend(u("MyriadPro-Regular"));
        d.extend(b" /Script 0 >> << /Name ");
        d.extend(u("Lora-Bold"));
        d.extend(b" /Script 0 >> ] /Other << /Name ");
        d.extend(u("Normal RGB"));
        d.extend(b" >> >>");
        let f = psd(&d).expect("reads");
        assert_eq!(f.needs.iter().map(|n| (n.name.as_str(), n.words.as_str())).collect::<Vec<_>>(), [("Lora-Bold", "Spring sale")]);
    }
}
