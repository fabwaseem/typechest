// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Writes a copy of a Word, PowerPoint or SVG file that names other fonts. The original is
//! only read.
use super::docs::{MAX_PART, MAX_TOTAL};
use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};

/// Attributes that hold a font's name in Office files.
const KEYS: &[&str] = &["ascii", "hAnsi", "cs", "eastAsia", "typeface", "font", "name", "val"];

fn escaped(s: &str) -> String {
    quick_xml::escape::escape(s).into_owned()
}

/// Replaces `key="Old"` with `key="New"` for the font attributes only.
fn office(xml: &str, names: &BTreeMap<String, String>, table: bool) -> String {
    let mut out = xml.to_string();
    for (old, new) in names {
        for k in KEYS {
            // Outside the font list, `name` and `val` mean other things.
            if (*k == "name" || *k == "val") && !table {
                continue;
            }
            for lead in [':', ' '] {
                let from = format!("{lead}{k}=\"{}\"", escaped(old));
                if out.contains(&from) {
                    out = out.replace(&from, &format!("{lead}{k}=\"{}\"", escaped(new)));
                }
            }
        }
    }
    out
}

fn svg(text: &str, names: &BTreeMap<String, String>) -> String {
    let mut out = text.to_string();
    for (old, new) in names {
        for (a, b) in [("\"", "\""), ("'", "'"), ("&quot;", "&quot;")] {
            out = out.replace(&format!("{a}{}{b}", escaped(old)), &format!("{a}{}{b}", escaped(new)));
        }
        for start in ["font-family=\"", "font-family:", "font-family: "] {
            for end in [",", "\"", ";", "}"] {
                out = out.replace(&format!("{start}{old}{end}"), &format!("{start}{new}{end}"));
            }
        }
    }
    out
}

pub fn can(kind: &str) -> bool {
    matches!(kind, "Word document" | "PowerPoint presentation" | "SVG picture")
}

pub fn swap(bytes: &[u8], names: &BTreeMap<String, String>) -> Result<Vec<u8>, String> {
    let broken = |_| "The copy could not be made, because part of the document cannot be read.".to_string();
    if !bytes.starts_with(b"PK\x03\x04") {
        let text = std::str::from_utf8(bytes).map_err(|_| "Only plain SVG files can be copied with other fonts.")?;
        return Ok(svg(text, names).into_bytes());
    }
    let mut from = zip::ZipArchive::new(Cursor::new(bytes)).map_err(broken)?;
    let mut to = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut total = 0;
    for i in 0..from.len() {
        let mut f = from.by_index(i).map_err(broken)?;
        let name = f.name().map_err(broken)?.to_string();
        if name.ends_with(".xml") && (name.starts_with("word/") || name.starts_with("ppt/")) {
            let mut xml = String::new();
            f.by_ref().take(MAX_PART + 1).read_to_string(&mut xml).map_err(|_| "Part of the document cannot be read.")?;
            total += xml.len() as u64;
            // Cut text would make a broken copy, so a part that is too large ends it.
            if xml.len() as u64 > MAX_PART || total > MAX_TOTAL {
                return Err("The document unpacks to an unreasonable size.".into());
            }
            let new = office(&xml, names, name.ends_with("fontTable.xml"));
            let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            to.start_file(name, o).map_err(broken)?;
            to.write_all(new.as_bytes()).map_err(|e| e.to_string())?;
        } else {
            to.raw_copy_file(f).map_err(broken)?;
        }
    }
    Ok(to.finish().map_err(broken)?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::docs;

    #[test]
    fn copies_name_the_new_font_and_keep_the_words() {
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (n, b) in [
            ("word/document.xml", r#"<w:document><w:p><w:r><w:rPr><w:rFonts w:ascii="Lora &amp; Co" w:hAnsi="Lora &amp; Co"/></w:rPr><w:t>Lora &amp; Co stays</w:t></w:r></w:p></w:document>"#),
            ("word/fontTable.xml", r#"<w:fonts><w:font w:name="Lora &amp; Co"/></w:fonts>"#),
            ("media/x.png", "not xml"),
        ] {
            z.start_file(n, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b.as_bytes()).unwrap();
        }
        let old = z.finish().unwrap().into_inner();
        let new = swap(&old, &BTreeMap::from([("Lora & Co".to_string(), "Work \"Sans\"".to_string())])).unwrap();
        let d = docs::scan(&new).unwrap();
        assert_eq!((d.needs.len(), d.needs[0].name.as_str(), d.needs[0].words.as_str()), (1, "Work \"Sans\"", "Lora & Co stays"));
        let s = swap(br#"<svg><text font-family="Lobster, cursive">Lobster</text></svg>"#, &BTreeMap::from([("Lobster".into(), "Pacifico".into())])).unwrap();
        assert_eq!(String::from_utf8(s).unwrap(), r#"<svg><text font-family="Pacifico, cursive">Lobster</text></svg>"#);
    }
}
