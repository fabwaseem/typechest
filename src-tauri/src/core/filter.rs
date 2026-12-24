// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! The catalogue in memory: filtering, grouping into families, and counts for each filter.
use super::classify::Class;
use super::meta::FaceMeta;
use super::sfnt::Format;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    /// A folder the user added.
    Folder,
    /// The fonts that come with Typechest.
    Sample,
    /// Already installed in Windows. Never changed.
    Windows,
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub id: i64,
    pub file: i64,
    pub folder: i64,
    pub origin: Origin,
    pub path: String,
    pub hash: String,
    pub format: Format,
    pub added: i64,
    pub meta: FaceMeta,
    pub langs: u128,
    pub family_key: String,
    /// Lower-case text that the search box looks through.
    pub haystack: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Filter {
    /// `all`, `active`, `windows`, `starred`, `recent`, `folder:1`, `project:1` or `tag:name`.
    pub scope: String,
    pub text: String,
    pub classes: Vec<Class>,
    /// Hundreds, such as 400. A variable font matches every weight in its range.
    pub weights: Vec<u16>,
    /// `condensed`, `normal` or `expanded`.
    pub widths: Vec<String>,
    /// `italic`, `upright` or `variable`.
    pub styles: Vec<String>,
    /// Positions in `langs::LANGUAGES`. All must be supported.
    pub langs: Vec<u8>,
    /// All must be present.
    pub features: Vec<String>,
    pub foundries: Vec<String>,
    pub licences: Vec<super::classify::Licence>,
    pub tags: Vec<String>,
    pub formats: Vec<Format>,
}

/// What the user attached to families and fonts.
#[derive(Debug, Default, Clone)]
pub struct Marks {
    pub starred: HashSet<String>,
    pub tags: HashMap<String, Vec<String>>,
    pub classes: HashMap<String, Class>,
    pub active: HashSet<i64>,
    pub projects: HashMap<i64, HashSet<i64>>,
}

impl Marks {
    pub fn class(&self, e: &Entry) -> Class {
        self.classes.get(&e.family_key).copied().unwrap_or(e.meta.class)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Family {
    pub key: String,
    pub name: String,
    pub class: Class,
    pub foundry: String,
    pub faces: Vec<i64>,
    /// The face that stands for the family on the drawer front.
    pub lead: i64,
    pub lead_sample: Option<String>,
    pub active: usize,
    pub windows: usize,
    pub damaged: usize,
    pub variable: bool,
    pub starred: bool,
    pub tags: Vec<String>,
    pub added: i64,
}

fn width_name(w: f32) -> &'static str {
    if w < 95.0 {
        "condensed"
    } else if w > 105.0 {
        "expanded"
    } else {
        "normal"
    }
}

fn weight_range(m: &FaceMeta) -> (f32, f32) {
    m.axes
        .iter()
        .find(|a| a.tag == "wght")
        .map_or((f32::from(m.weight), f32::from(m.weight)), |a| (a.min, a.max))
}

fn has_weight(m: &FaceMeta, w: u16) -> bool {
    let (lo, hi) = weight_range(m);
    let w = f32::from(w);
    lo < w + 50.0 && hi >= w - 50.0
}

pub fn in_scope(e: &Entry, scope: &str, marks: &Marks, recent_after: i64) -> bool {
    let own = e.origin != Origin::Windows;
    match scope {
        "" | "all" => own,
        "any" => true,
        "active" => marks.active.contains(&e.id),
        "windows" => !own,
        "starred" => marks.starred.contains(&e.family_key),
        "recent" => own && e.added >= recent_after,
        s => {
            if let Some(id) = s.strip_prefix("folder:") {
                id.parse() == Ok(e.folder)
            } else if let Some(id) = s.strip_prefix("project:") {
                id.parse::<i64>()
                    .ok()
                    .and_then(|id| marks.projects.get(&id))
                    .is_some_and(|p| p.contains(&e.id))
            } else if let Some(t) = s.strip_prefix("tag:") {
                marks.tags.get(&e.family_key).is_some_and(|ts| ts.iter().any(|x| x == t))
            } else {
                false
            }
        }
    }
}

pub fn matches(e: &Entry, f: &Filter, marks: &Marks) -> bool {
    let m = &e.meta;
    f.text
        .split_whitespace()
        .all(|w| e.haystack.contains(&w.to_lowercase()))
        && (f.classes.is_empty() || f.classes.contains(&marks.class(e)))
        && (f.weights.is_empty() || f.weights.iter().any(|&w| has_weight(m, w)))
        && (f.widths.is_empty() || f.widths.iter().any(|w| w == width_name(m.width)))
        && f.styles.iter().all(|s| match s.as_str() {
            "italic" => m.italic,
            "upright" => !m.italic,
            "variable" => !m.axes.is_empty(),
            _ => false,
        })
        && f.langs.iter().all(|&l| l < 128 && e.langs & 1 << l != 0)
        && f.features.iter().all(|t| m.features.split(' ').any(|x| x == t))
        && (f.foundries.is_empty() || f.foundries.contains(&m.foundry))
        && (f.licences.is_empty() || f.licences.contains(&m.licence))
        && (f.formats.is_empty() || f.formats.contains(&e.format))
        && (f.tags.is_empty()
            || marks
                .tags
                .get(&e.family_key)
                .is_some_and(|t| f.tags.iter().all(|x| t.contains(x))))
}

/// How well a face stands for its family: upright, regular weight, normal width, whole.
fn lead_score(m: &FaceMeta) -> (bool, bool, u16, u32) {
    (
        m.damaged(),
        m.italic,
        m.weight.abs_diff(400),
        (m.width - 100.0).abs() as u32,
    )
}

pub fn group<'a>(entries: impl Iterator<Item = &'a Entry>, marks: &Marks, sort: &str) -> Vec<Family> {
    let mut by: HashMap<&str, Vec<&Entry>> = HashMap::new();
    for e in entries {
        by.entry(&e.family_key).or_default().push(e);
    }
    let mut out: Vec<Family> = by
        .into_iter()
        .filter_map(|(key, mut es)| {
            es.sort_by(|a, b| {
                let k = |e: &Entry| (e.meta.width as u32, e.meta.weight, e.meta.italic);
                k(a).cmp(&k(b)).then_with(|| a.meta.style.cmp(&b.meta.style)).then(a.id.cmp(&b.id))
            });
            let lead = es.iter().min_by_key(|e| lead_score(&e.meta))?;
            Some(Family {
                key: key.to_string(),
                name: lead.meta.family.clone(),
                class: marks.class(lead),
                foundry: lead.meta.foundry.clone(),
                lead: lead.id,
                lead_sample: lead.meta.sample.clone(),
                active: es.iter().filter(|e| marks.active.contains(&e.id)).count(),
                windows: es.iter().filter(|e| e.origin == Origin::Windows).count(),
                damaged: es.iter().filter(|e| e.meta.damaged()).count(),
                variable: es.iter().any(|e| !e.meta.axes.is_empty()),
                starred: marks.starred.contains(key),
                tags: marks.tags.get(key).cloned().unwrap_or_default(),
                added: es.iter().map(|e| e.added).max().unwrap_or(0),
                faces: es.iter().map(|e| e.id).collect(),
            })
        })
        .collect();
    out.sort_by(|a, b| a.key.cmp(&b.key));
    match sort {
        "newest" => out.sort_by_key(|f| std::cmp::Reverse(f.added)),
        "styles" => out.sort_by_key(|f| std::cmp::Reverse(f.faces.len())),
        "class" => out.sort_by_key(|f| f.class as u8),
        "foundry" => out.sort_by(|a, b| {
            (a.foundry.is_empty(), a.foundry.to_lowercase()).cmp(&(b.foundry.is_empty(), b.foundry.to_lowercase()))
        }),
        _ => {}
    }
    out
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Facets {
    pub classes: BTreeMap<String, u32>,
    pub weights: BTreeMap<u16, u32>,
    pub widths: BTreeMap<String, u32>,
    pub styles: BTreeMap<String, u32>,
    pub langs: BTreeMap<u8, u32>,
    pub features: BTreeMap<String, u32>,
    pub foundries: BTreeMap<String, u32>,
    pub licences: BTreeMap<String, u32>,
    pub formats: BTreeMap<String, u32>,
}

fn word<T: Serialize>(v: &T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(Into::into))
        .unwrap_or_default()
}

pub fn facets<'a>(entries: impl Iterator<Item = &'a Entry>, marks: &Marks) -> Facets {
    let mut f = Facets::default();
    let (mut classes, mut licences, mut formats) = (HashMap::new(), HashMap::new(), HashMap::new());
    let mut features: HashMap<&str, u32> = HashMap::new();
    let mut langs = [0u32; 128];
    for e in entries {
        let m = &e.meta;
        *classes.entry(marks.class(e)).or_default() += 1;
        *licences.entry(m.licence).or_default() += 1;
        *formats.entry(word(&e.format)).or_default() += 1;
        for w in (100..=900).step_by(100).filter(|&w| has_weight(m, w)) {
            *f.weights.entry(w).or_default() += 1;
        }
        *f.widths.entry(width_name(m.width).into()).or_default() += 1;
        *f.styles.entry(if m.italic { "italic" } else { "upright" }.into()).or_default() += 1;
        if !m.axes.is_empty() {
            *f.styles.entry("variable".into()).or_default() += 1;
        }
        let mut bits = e.langs;
        while bits != 0 {
            langs[bits.trailing_zeros() as usize] += 1;
            bits &= bits - 1;
        }
        for t in m.features.split(' ').filter(|t| !t.is_empty()) {
            *features.entry(t).or_default() += 1;
        }
        if !m.foundry.is_empty() {
            match f.foundries.get_mut(&m.foundry) {
                Some(n) => *n += 1,
                None => {
                    f.foundries.insert(m.foundry.clone(), 1);
                }
            }
        }
    }
    f.classes = classes.into_iter().map(|(k, n)| (word(&k), n)).collect();
    f.licences = licences.into_iter().map(|(k, n)| (word(&k), n)).collect();
    f.formats = formats.into_iter().collect();
    f.features = features.into_iter().map(|(k, n)| (k.to_string(), n)).collect();
    f.langs = (0u8..128).filter(|&i| langs[i as usize] > 0).map(|i| (i, langs[i as usize])).collect();
    f
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::core::classify::{Embedding, Licence};
    use crate::core::meta::Axis;

    pub fn entry(id: i64, family: &str, style: &str, weight: u16) -> Entry {
        Entry {
            id,
            file: id,
            folder: 1,
            origin: Origin::Folder,
            path: format!("C:/f/{id}.ttf"),
            hash: format!("{id:064x}"),
            format: Format::Ttf,
            added: id,
            meta: FaceMeta {
                index: 0,
                family: family.into(),
                style: style.into(),
                full_name: format!("{family} {style}"),
                ps_name: format!("{family}-{style}"),
                gdi_family: family.into(),
                version: "1".into(),
                weight,
                width: 100.0,
                italic: style.contains("Italic"),
                class: Class::Sans,
                foundry: "Acme".into(),
                designer: String::new(),
                licence: Licence::Ofl,
                embedding: Embedding::Installable,
                glyphs: 10,
                axes: vec![],
                features: "kern liga".into(),
                langs: "5".into(),
                sample: None,
                print: vec![],
                problems: vec![],
            },
            langs: 5,
            family_key: family.to_lowercase(),
            haystack: format!("{family} {style} acme").to_lowercase(),
        }
    }

    fn hits(es: &[Entry], f: Filter) -> Vec<i64> {
        es.iter().filter(|e| matches(e, &f, &Marks::default())).map(|e| e.id).collect()
    }

    #[test]
    fn filters_combine() {
        let mut es = vec![entry(1, "Inter", "Regular", 400), entry(2, "Inter", "Bold Italic", 700), entry(3, "Lora", "Regular", 400)];
        es[2].meta.axes = vec![Axis { tag: "wght".into(), name: "Weight".into(), min: 400.0, default: 400.0, max: 700.0 }];
        assert_eq!(hits(&es, Filter { text: "bold INTER".into(), ..Default::default() }), [2]);
        // The variable font reaches bold as well.
        assert_eq!(hits(&es, Filter { weights: vec![700], ..Default::default() }), [2, 3]);
        assert_eq!(hits(&es, Filter { weights: vec![700], styles: vec!["upright".into()], ..Default::default() }), [3]);
        assert_eq!(hits(&es, Filter { langs: vec![0, 2], ..Default::default() }), [1, 2, 3]);
        assert!(hits(&es, Filter { langs: vec![1], ..Default::default() }).is_empty());
        assert_eq!(hits(&es, Filter { features: vec!["liga".into()], ..Default::default() }).len(), 3);
        assert!(hits(&es, Filter { features: vec!["lig".into()], ..Default::default() }).is_empty());
    }

    #[test]
    fn groups_pick_a_fair_lead() {
        let es = [entry(1, "Inter", "Black", 900), entry(2, "Inter", "Regular", 400), entry(3, "Inter", "Italic", 400)];
        let g = group(es.iter(), &Marks::default(), "name");
        assert_eq!(g.len(), 1);
        assert_eq!((g[0].lead, g[0].faces.as_slice()), (2, &[2, 3, 1][..]));
    }

    #[test]
    fn scopes() {
        let mut e = entry(1, "Inter", "Regular", 400);
        let mut m = Marks::default();
        m.projects.insert(4, [1].into());
        m.tags.insert("inter".into(), vec!["web".into()]);
        assert!(in_scope(&e, "all", &m, 0) && in_scope(&e, "project:4", &m, 0) && in_scope(&e, "tag:web", &m, 0));
        assert!(!in_scope(&e, "project:5", &m, 0) && !in_scope(&e, "windows", &m, 0) && !in_scope(&e, "nonsense", &m, 0));
        e.origin = Origin::Windows;
        assert!(!in_scope(&e, "all", &m, 0) && in_scope(&e, "windows", &m, 0));
    }
}
