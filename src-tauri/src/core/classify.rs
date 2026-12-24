// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Style class, foundry and licence. Fonts describe themselves poorly, so each answer comes
//! from the most reliable field that is filled in, and is `Unsorted` or `Unknown` otherwise.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Class {
    Sans,
    Serif,
    Slab,
    Mono,
    Script,
    Display,
    Symbol,
    #[default]
    Unsorted,
}

pub struct Hints<'a> {
    pub family: &'a str,
    /// Ten PANOSE bytes from `OS/2`.
    pub panose: &'a [u8],
    /// High byte of `sFamilyClass`.
    pub family_class: u8,
    pub fixed_pitch: bool,
    pub symbol: bool,
}

fn word(name: &str, words: &[&str]) -> bool {
    let name = name.to_lowercase();
    let parts: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).collect();
    words.iter().any(|w| parts.contains(w))
}

/// Well-known open families that say nothing about themselves.
const DISPLAY: &[&str] = &[
    "abril fatface", "alfa slab one", "anton", "bangers", "bebas neue", "black ops one", "bungee", "bungee shade", "fascinate",
    "fredoka one", "limelight", "londrina solid", "monoton", "passion one", "press start 2p", "righteous", "rubik mono one",
    "titan one", "ultra", "unifrakturcook", "unifrakturmaguntia",
];
const SCRIPT: &[&str] = &[
    "allura", "amatic sc", "caveat", "comforter", "cookie", "courgette", "great vibes", "indie flower", "kalam", "kaushan script",
    "lobster", "lobster two", "pacifico", "parisienne", "patrick hand", "permanent marker", "sacramento", "satisfy", "shadows into light",
    "tangerine", "yellowtail",
];

pub fn class(h: &Hints) -> Class {
    let known = h.family.to_lowercase();
    if DISPLAY.contains(&known.as_str()) {
        return Class::Display;
    }
    if SCRIPT.contains(&known.as_str()) {
        return Class::Script;
    }
    let p = |i: usize| h.panose.get(i).copied().unwrap_or(0);
    if h.symbol || p(0) == 5 || word(h.family, &["icons", "symbols", "dingbats", "emoji", "ornaments"]) {
        return Class::Symbol;
    }
    if h.fixed_pitch || (p(0) == 2 && p(3) == 9) || word(h.family, &["mono", "code", "console", "typewriter"]) {
        return Class::Mono;
    }
    if word(h.family, &["slab", "egyptian"]) {
        return Class::Slab;
    }
    if word(h.family, &["display", "poster", "stencil", "blackletter", "inline"])
        && !word(h.family, &["sans", "serif"])
    {
        return Class::Display;
    }
    if word(h.family, &["script", "handwriting", "hand", "brush", "calligraphy", "signature"]) {
        return Class::Script;
    }
    match (p(0), p(1)) {
        (3, _) => return Class::Script,
        (4, _) => return Class::Display,
        // PANOSE serif styles: 2 to 10 have serifs, 11 to 15 do not.
        (2, 6) => return Class::Slab,
        (2, 2..=10) => return Class::Serif,
        (2, 11..=15) => return Class::Sans,
        _ => {}
    }
    match h.family_class {
        1..=4 | 7 => Class::Serif,
        5 => Class::Slab,
        8 => Class::Sans,
        9 => Class::Display,
        10 => Class::Script,
        12 => Class::Symbol,
        _ if word(h.family, &["sans", "grotesk", "grotesque", "gothic"]) => Class::Sans,
        _ if word(h.family, &["serif", "antiqua", "roman"]) => Class::Serif,
        _ => Class::Unsorted,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Licence {
    /// SIL Open Font License.
    Ofl,
    Apache,
    /// Other wording that allows free use.
    Free,
    /// States terms that are not a known free licence.
    Commercial,
    Unknown,
}

pub fn licence(text: &str, url: &str, copyright: &str) -> Licence {
    let all = format!("{text} {url} {copyright}").to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| all.contains(w));
    if has(&["open font license", "open font licence", "scripts.sil.org/ofl", "openfontlicense"]) {
        Licence::Ofl
    } else if has(&["apache license", "apache.org/licenses"]) {
        Licence::Apache
    } else if has(&["creative commons", "creativecommons.org", "public domain", "gnu general public", "mit license", "bitstream vera", "ubuntu font licence"]) {
        Licence::Free
    } else if !text.trim().is_empty() || !url.trim().is_empty() {
        Licence::Commercial
    } else {
        Licence::Unknown
    }
}

/// What `OS/2 fsType` lets a document do with the font.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Embedding {
    Installable,
    Editable,
    Preview,
    Restricted,
}

pub fn embedding(fs_type: u16) -> Embedding {
    // When several bits are set, the least strict one counts.
    match fs_type & 0xE {
        0 => Embedding::Installable,
        b if b & 8 != 0 => Embedding::Editable,
        b if b & 4 != 0 => Embedding::Preview,
        _ => Embedding::Restricted,
    }
}

/// Names for the four-letter vendor codes seen most often.
pub fn vendor(code: &str) -> Option<&'static str> {
    Some(match code.trim() {
        "ADBE" | "ADBO" => "Adobe",
        "GOOG" => "Google",
        "MS" => "Microsoft",
        "MONO" => "Monotype",
        "LINO" => "Linotype",
        "ITC" => "ITC",
        "URW" | "URW+" => "URW",
        "APPL" => "Apple",
        "B&H" => "Bigelow & Holmes",
        "BITS" => "Bitstream",
        "IBM" => "IBM",
        "PARA" => "ParaType",
        "SIL" => "SIL International",
        "OMNI" => "Omnibus-Type",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn of(family: &str, panose: &[u8], fc: u8, mono: bool) -> Class {
        class(&Hints { family, panose, family_class: fc, fixed_pitch: mono, symbol: false })
    }
    #[test]
    fn classes() {
        assert_eq!(of("Courier", &[], 0, true), Class::Mono);
        assert_eq!(of("X", &[2, 11, 6], 0, false), Class::Sans);
        assert_eq!(of("X", &[2, 2, 6], 0, false), Class::Serif);
        assert_eq!(of("Roboto Slab", &[2, 0], 0, false), Class::Slab);
        assert_eq!(of("Monotony", &[], 0, false), Class::Unsorted);
        assert_eq!(of("X", &[], 8, false), Class::Sans);
        assert_eq!(of("Dancing Script", &[], 0, false), Class::Script);
    }
    #[test]
    fn licences_and_embedding() {
        assert_eq!(licence("This Font Software is licensed under the SIL Open Font License", "", ""), Licence::Ofl);
        assert_eq!(licence("See your EULA", "", ""), Licence::Commercial);
        assert_eq!(licence("", "", "Copyright 1999"), Licence::Unknown);
        assert_eq!(embedding(0), Embedding::Installable);
        assert_eq!(embedding(2), Embedding::Restricted);
        assert_eq!(embedding(0x104), Embedding::Preview);
        assert_eq!(embedding(12), Embedding::Editable);
    }
}
