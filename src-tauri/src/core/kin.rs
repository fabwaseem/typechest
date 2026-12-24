// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Font names: which family and style a name means, and well-known relatives that were
//! drawn to replace one another.
use super::docs::key;

/// Endings after the family, with the word they stand for.
const STYLES: &[(&str, &str)] = &[
    ("extrabold", "extrabold"), ("ultrabold", "extrabold"), ("semibold", "semibold"), ("demibold", "semibold"),
    ("extralight", "extralight"), ("ultralight", "extralight"), ("condensed", "condensed"), ("regular", ""),
    ("normal", ""), ("book", "book"), ("medium", "medium"), ("oblique", "italic"), ("italic", "italic"),
    ("black", "black"), ("heavy", "black"), ("light", "light"), ("thin", "thin"), ("bold", "bold"), ("demi", "semibold"),
    ("variable", ""), ("psmt", ""), ("mt", ""), ("ps", ""),
];
/// Short forms, only trusted after the hyphen of a PostScript name.
const SHORT: &[(&str, &str)] = &[
    ("bdit", "bold italic"), ("boldit", "bold italic"), ("semiboldit", "semibold italic"), ("mediumit", "medium italic"),
    ("lightit", "light italic"), ("it", "italic"), ("bd", "bold"), ("sb", "semibold"), ("md", "medium"), ("lt", "light"),
    ("blk", "black"), ("rg", ""), ("roman", ""), ("reg", ""), ("regu", ""), ("medi", "bold"), ("reguital", "italic"), ("mediital", "bold italic"), ("boldcn", "bold condensed"), ("cn", "condensed"),
];

/// Family and style of any name: `MinionPro-BoldIt` and `Minion Pro Bold Italic` agree.
pub fn split(name: &str) -> (String, String) {
    let mut found: Vec<&str> = Vec::new();
    let mut rest = name;
    if let Some((family, tail)) = name.split_once([',', '-']) {
        let t = key(tail);
        if let Some(s) = SHORT.iter().find(|s| s.0 == t) {
            found.extend(s.1.split(' ').filter(|w| !w.is_empty()));
            rest = family;
        }
    }
    let mut k = key(rest);
    'again: loop {
        for (end, word) in STYLES {
            if k.len() > end.len() + 1 && k.ends_with(end) {
                k.truncate(k.len() - end.len());
                if !word.is_empty() && !found.contains(word) {
                    found.push(word);
                }
                continue 'again;
            }
        }
        break;
    }
    found.sort_unstable();
    (k, found.join(" "))
}

pub fn weight(style: &str) -> Option<u16> {
    [
        ("extralight", 200), ("thin", 100), ("extrabold", 800), ("semibold", 600), ("light", 300), ("medium", 500),
        ("black", 900), ("bold", 700),
    ]
    .iter()
    .find(|w| style.split(' ').any(|s| s == w.0))
    .map(|w| w.1)
}

/// Each line holds designs that share widths or a model, closest first.
const KIN: &[&[&str]] = &[
    &["arial", "arimo", "liberationsans", "helvetica", "helveticaneue", "nimbussans", "texgyreheros"],
    &["timesnewroman", "tinos", "liberationserif", "times", "nimbusroman", "nimbusromno9l", "texgyretermes"],
    &["couriernew", "cousine", "liberationmono", "courier", "nimbusmonops", "texgyrecursor", "courierprime"],
    &["calibri", "carlito"],
    &["cambria", "caladea"],
    &["georgia", "gelasio"],
    &["segoeui", "selawik"],
    &["palatinolinotype", "palatino", "bookantiqua", "texgyrepagella", "p052"],
    &["itcavantgardegothic", "avantgarde", "centurygothic", "texgyreadventor", "urwgothic"],
    &["bookmanoldstyle", "itcbookman", "texgyrebonum"],
    &["centuryschoolbook", "newcenturyschoolbook", "texgyreschola", "c059"],
    &["garamond", "adobegaramondpro", "ebgaramond", "cormorantgaramond"],
    &["futura", "futurapt", "jost", "renner"],
    &["franklingothic", "itcfranklingothic", "librefranklin"],
    &["baskerville", "newbaskerville", "baskervilleoldface", "librebaskerville"],
    &["caslon", "adobecaslonpro", "librecaslontext"],
    &["bodoni", "bodonimt", "bodonimoda", "librebodoni"],
    &["minionpro", "crimsonpro", "ebgaramond", "cormorantgaramond"],
    &["myriadpro", "sourcesans3", "sourcesanspro", "ptsans"],
    &["gotham", "proximanova", "montserrat"],
    &["dmsans", "poppins"],
    &["comicsansms", "comicrelief", "comicneue"],
];

/// Relatives of a family, closest first.
pub fn of(family: &str) -> Vec<&'static str> {
    KIN.iter()
        .filter(|k| k.contains(&family))
        .flat_map(|k| k.iter().copied())
        .filter(|f| *f != family)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_from_every_program_agree() {
        let s = |a: &str| split(a);
        let is = |a: &str, f: &str, st: &str| assert_eq!(s(a), (f.to_string(), st.to_string()), "{a}");
        is("Minion Pro Bold Italic", "minionpro", "bold italic");
        is("MinionPro-BoldIt", "minionpro", "bold italic");
        is("MinionPro-It", "minionpro", "italic");
        is("ArialMT", "arial", "");
        is("TimesNewRomanPSMT", "timesnewroman", "");
        is("DM Sans", "dmsans", "");
        is("DMSans-Regular", "dmsans", "");
        is("TimesNewRomanPS-BoldItalicMT", "timesnewroman", "bold italic");
        is("NimbusRomNo9L-Medi", "nimbusromno9l", "bold");
        is("Arial,Bold", "arial", "bold");
        is("Arial-BoldMT", "arial", "bold");
        is("Inter SemiBold", "inter", "semibold");
        assert_eq!(weight("bold italic"), Some(700));
        assert_eq!(of("calibri"), ["carlito"]);
    }
}
