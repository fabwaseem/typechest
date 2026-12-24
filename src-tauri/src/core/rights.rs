// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! What a font may be used for, from its own licence text, its embedding setting and the
//! licence the user recorded. It explains what the file says. It is not legal advice.
use super::classify::{Embedding, Licence};
use serde::{Deserialize, Serialize};

/// How work leaves the studio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Use {
    /// Print, or a PDF.
    Pdf,
    /// A Word or PowerPoint file with the fonts stored inside.
    Office,
    Web,
    App,
    /// The font files themselves, to a printer or a colleague.
    Send,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Yes,
    Check,
    No,
}

/// What the user noted about a licence they bought.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Owned {
    pub seller: String,
    pub order: String,
    pub seats: Option<u32>,
    pub covers: Vec<Use>,
    /// `2027-03-31`, or empty when it does not end.
    pub until: String,
    /// A receipt or licence file on this PC.
    pub proof: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ruling {
    #[serde(rename = "use")]
    pub kind: Use,
    pub verdict: Verdict,
    pub why: String,
}

pub struct Facts<'a> {
    pub licence: Licence,
    pub embedding: Embedding,
    pub windows: bool,
    pub owned: Option<&'a Owned>,
    /// Today, as `2026-12-24`.
    pub today: &'a str,
}

pub fn rule(kind: Use, f: &Facts) -> Ruling {
    use Verdict::{Check, No, Yes};
    let say = |verdict, why: &str| Ruling { kind, verdict, why: why.into() };
    if let Some(o) = f.owned {
        let ended = !o.until.is_empty() && o.until.as_str() < f.today;
        let from = match (o.seller.trim(), o.order.trim()) {
            ("", "") => String::new(),
            (s, "") => format!(" from {s}"),
            ("", n) => format!(", order {n}"),
            (s, n) => format!(" from {s}, order {n}"),
        };
        if ended {
            return say(No, &format!("Your licence{from} ended on {}. Renew it, or use another font.", o.until));
        }
        if o.covers.contains(&kind) {
            return say(Yes, &format!("Covered by your licence{from}."));
        }
    }
    let name = match f.licence {
        Licence::Ofl => "The Open Font License",
        Licence::Apache => "The Apache License",
        _ => "",
    };
    if !name.is_empty() {
        return say(
            Yes,
            &match kind {
                Use::Pdf | Use::Office => format!("{name} allows this."),
                Use::Web => format!("{name} allows this. Keep the font's own copyright notice in the file."),
                Use::App | Use::Send => format!("{name} allows this when its text goes along with the font."),
            },
        );
    }
    let short = f.owned.is_some();
    match (kind, f.embedding) {
        (Use::Pdf | Use::Office, Embedding::Restricted) => {
            say(No, "The maker does not allow this font inside a document. Turn the text into outlines, or ask the maker.")
        }
        (Use::Office, Embedding::Preview) => {
            say(No, "The maker allows this font for viewing and printing only, not inside a file others can edit.")
        }
        (Use::Pdf, _) => say(Yes, "The font's own embedding setting allows it in a PDF."),
        (Use::Office, _) => say(Yes, "The font's own embedding setting allows it in an editable file."),
        _ if f.licence == Licence::Free => say(Check, "This font has a free licence with its own terms. Read them for this use."),
        _ if short => say(Check, "The licence you noted does not list this use. Ask the seller, or add it to the note."),
        (Use::Web, _) => say(Check, "A website needs a web licence. A desktop licence rarely includes one."),
        (Use::App, _) => say(Check, "An app or game needs its own licence. A desktop licence rarely includes one."),
        (Use::Send, _) if f.windows => {
            say(No, "This font is installed on this computer. If it came with the system or Office, its file may not be passed on.")
        }
        (Use::Send, _) => say(Check, "Most desktop licences forbid passing the file on. Send a PDF, or ask the maker."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rulings_follow_licence_setting_and_note() {
        let f = |licence, embedding, owned| Facts { licence, embedding, windows: false, owned, today: "2026-12-24" };
        let v = |k, x: &Facts| rule(k, x).verdict;
        let ofl = f(Licence::Ofl, Embedding::Restricted, None);
        assert!([Use::Pdf, Use::Office, Use::Web, Use::App, Use::Send].iter().all(|k| v(*k, &ofl) == Verdict::Yes));
        let shop = f(Licence::Commercial, Embedding::Preview, None);
        assert_eq!(
            [Use::Pdf, Use::Office, Use::Web, Use::Send].map(|k| v(k, &shop)),
            [Verdict::Yes, Verdict::No, Verdict::Check, Verdict::Check]
        );
        assert_eq!(v(Use::Pdf, &f(Licence::Unknown, Embedding::Restricted, None)), Verdict::No);
        let own = Owned { covers: vec![Use::Web], order: "A-17".into(), until: "2027-01-01".into(), ..Owned::default() };
        let r = rule(Use::Web, &f(Licence::Commercial, Embedding::Preview, Some(&own)));
        assert_eq!((r.verdict, r.why.contains("A-17")), (Verdict::Yes, true));
        let own = Owned { until: "2026-12-23".into(), ..own.clone() };
        assert_eq!(v(Use::Web, &f(Licence::Commercial, Embedding::Preview, Some(&own))), Verdict::No);
    }
}
