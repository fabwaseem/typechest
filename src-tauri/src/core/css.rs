// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! `@font-face` rules for chosen fonts, ready to paste or save beside copies of the files.
use super::meta::Axis;
use serde::Deserialize;

pub struct CssFace<'a> {
    pub family: &'a str,
    pub file_name: &'a str,
    pub format: &'a str,
    pub weight: u16,
    pub width: f32,
    pub italic: bool,
    pub axes: &'a [Axis],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairCss {
    pub heading_family: String,
    pub heading_weight: u16,
    pub heading_italic: bool,
    pub heading_size: f32,
    pub heading_leading: f32,
    pub body_family: String,
    pub body_weight: u16,
    pub body_italic: bool,
    pub body_size: f32,
    pub body_leading: f32,
}

/// A CSS string. Quotes, backslashes and line ends cannot break out of it.
pub fn quoted(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn url(name: &str) -> String {
    let mut out = String::new();
    for b in name.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub fn font_faces(faces: &[CssFace]) -> String {
    let mut out = String::new();
    for f in faces {
        let axis = |t: &str| f.axes.iter().find(|a| a.tag == t);
        let weight = axis("wght").map_or(f.weight.to_string(), |a| format!("{} {}", a.min, a.max));
        out.push_str("@font-face {\n");
        out.push_str(&format!("  font-family: {};\n", quoted(f.family)));
        out.push_str(&format!(
            "  src: url(\"{}\") format(\"{}\");\n",
            url(f.file_name),
            f.format
        ));
        out.push_str(&format!("  font-weight: {weight};\n"));
        match axis("wdth") {
            Some(a) => out.push_str(&format!("  font-stretch: {}% {}%;\n", a.min, a.max)),
            None if (f.width - 100.0).abs() > 0.5 => {
                out.push_str(&format!("  font-stretch: {}%;\n", f.width));
            }
            None => {}
        }
        out.push_str(if f.italic { "  font-style: italic;\n" } else { "  font-style: normal;\n" });
        out.push_str("  font-display: swap;\n}\n\n");
    }
    out.trim_end().to_string() + "\n"
}

pub fn pairing(p: &PairCss) -> String {
    let rule = |selector: &str, family: &str, weight: u16, italic: bool, size: f32, leading: f32| {
        format!(
            "{selector} {{\n  font-family: {};\n  font-weight: {weight};\n{}  font-size: {}rem;\n  line-height: {};\n}}\n",
            quoted(family),
            if italic { "  font-style: italic;\n" } else { "" },
            (size / 16.0 * 1000.0).round() / 1000.0,
            (leading * 100.0).round() / 100.0
        )
    };
    format!(
        "{}\n{}",
        rule("h1, h2, h3", &p.heading_family, p.heading_weight, p.heading_italic, p.heading_size, p.heading_leading),
        rule("body", &p.body_family, p.body_weight, p.body_italic, p.body_size, p.body_leading)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn escapes_and_ranges() {
        let axes = [Axis { tag: "wght".into(), name: "Weight".into(), min: 100.0, default: 400.0, max: 900.0 }];
        let css = font_faces(&[CssFace {
            family: "A\"; } body { x",
            file_name: "My Font[wght].ttf",
            format: "truetype",
            weight: 400,
            width: 100.0,
            italic: false,
            axes: &axes,
        }]);
        assert!(css.contains(r#"font-family: "A\"; } body { x";"#), "{css}");
        assert!(css.contains("My%20Font%5Bwght%5D.ttf"));
        assert!(css.contains("font-weight: 100 900;"));
    }
}
