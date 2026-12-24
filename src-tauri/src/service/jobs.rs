// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Client jobs: which fonts the client's files need, what stands in for the missing ones,
//! turning exactly those on and off, and what may be handed over at the end.
use super::library::{Library, PATIENCE, Switched, active_key, label, short_version, unreadable};
use crate::core::alike::{Alike, Letter, far};
use crate::core::classify::{Class, Licence};
use crate::core::docs::{self, Need, key};
use crate::core::filter::{Entry, Origin};
use crate::core::kin;
use crate::core::rights::{self, Facts, Owned, Ruling, Use};
use crate::core::sfnt::Severity;
use crate::db::{ident, now};
use crate::error::{AppError, Result};
use crate::worker::Request;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

/// Fonts whose outlines are compared after the quick look at every font's widths.
const CLOSE_LOOK: usize = 48;
const SHOWN: usize = 6;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct JobFile {
    pub path: String,
    pub kind: String,
    pub problem: Option<String>,
    /// When the file was last changed, to notice a newer one.
    pub mtime: i64,
    pub needs: Vec<Need>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub ident: String,
    pub label: String,
    #[serde(default)]
    pub family: String,
    pub face: Option<i64>,
    pub alike: Alike,
    /// Why it is offered when no letters could be compared.
    pub why: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Handover {
    pub at: i64,
    pub folder: String,
    pub sent: usize,
    pub kept: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Data {
    pub client: String,
    pub files: Vec<JobFile>,
    /// Chosen stand-ins, by the font they replace.
    pub swaps: BTreeMap<String, Candidate>,
    /// The closest fonts found, best first.
    pub offers: BTreeMap<String, Vec<Candidate>>,
    /// How the font of the right name compares with the letters in the proof.
    pub checks: BTreeMap<String, Candidate>,
    pub uses: BTreeSet<Use>,
    /// Fonts this job turned on, so that only those are turned off again.
    pub on: Vec<String>,
    pub ready: bool,
    pub sample: bool,
    pub made: i64,
    pub handovers: Vec<Handover>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Job {
    pub id: i64,
    pub name: String,
    pub data: Data,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobRow {
    pub id: i64,
    pub name: String,
    pub client: String,
    pub files: usize,
    pub fonts: usize,
    pub missing: usize,
    pub ready: bool,
    pub sample: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Windows,
    On,
    Library,
    Swapped,
    Missing,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ask {
    pub key: String,
    pub name: String,
    /// Positions in the job's list of files.
    pub files: Vec<usize>,
    pub status: Status,
    /// Fonts of that name in the library.
    pub faces: Vec<i64>,
    pub family: Option<String>,
    pub label: Option<String>,
    /// Styles of the same family that are here when the right one is not.
    pub near: Vec<String>,
    pub embedded: bool,
    pub words: String,
    /// How many different letters are known, and how many with their shape.
    pub letters: usize,
    pub shapes: usize,
    /// False when the search for a stand-in was stopped before this font.
    pub compared: bool,
    /// Set when the client used another version than the one here.
    pub versions: Option<(String, String)>,
    pub check: Option<Candidate>,
    pub swap: Option<Candidate>,
    pub offer: Option<Candidate>,
    pub rulings: Vec<Ruling>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileView {
    pub path: String,
    pub name: String,
    pub kind: String,
    pub problem: Option<String>,
    /// `same`, `changed` or `gone`.
    pub state: &'static str,
    pub can_copy: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobView {
    pub id: i64,
    pub name: String,
    pub client: String,
    pub sample: bool,
    pub ready: bool,
    pub files: Vec<FileView>,
    pub asks: Vec<Ask>,
    pub uses: BTreeSet<Use>,
    pub handovers: Vec<Handover>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Detail {
    /// The file that shows the letters.
    pub source: Option<String>,
    pub letters: Vec<Letter>,
    pub words: String,
    pub offers: Vec<Candidate>,
}

/// `2026-12-24` in universal time.
pub fn today() -> String {
    let days = now().div_euclid(86_400_000) + 719_468;
    let era = days.div_euclid(146_097);
    let doe = days.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{m:02}-{d:02}", yoe + era * 400 + i64::from(m <= 2))
}

pub fn mtime(p: &Path) -> Option<i64> {
    let t = std::fs::metadata(p).ok()?.modified().ok()?;
    Some(t.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as i64)
}

/// One key for a font however each program writes its name.
pub fn need_key(n: &Need) -> String {
    let (f, s) = kin::split(n.ps.as_deref().unwrap_or(&n.name));
    // Some makers write short names inside the font, so the plain name decides the family.
    let family = if n.ps.is_some() { kin::split(&n.name).0 } else { f };
    if s.is_empty() { family } else { format!("{family} {s}") }
}

/// Word, PowerPoint and SVG name a family. Its bold and italic may be needed too.
fn whole_family(kind: &str) -> bool {
    matches!(kind, "Word document" | "PowerPoint presentation" | "SVG picture" | NATIVE)
}
const NATIVE: &str = "InDesign document (INDD)";

struct Wanted {
    key: String,
    need: Need,
    files: Vec<usize>,
    whole: bool,
}

/// The same font asked for by several files becomes one line that knows all they know.
fn wanted(files: &[JobFile]) -> Vec<Wanted> {
    let mut out: BTreeMap<String, Wanted> = BTreeMap::new();
    for (i, f) in files.iter().enumerate() {
        for n in &f.needs {
            let k = need_key(n);
            if k.is_empty() {
                continue;
            }
            let w = out.entry(k.clone()).or_insert_with(|| Wanted { key: k, need: Need::new(&n.name), files: vec![], whole: false });
            if w.files.last() != Some(&i) {
                w.files.push(i);
            }
            w.whole |= whole_family(&f.kind);
            let m = &mut w.need;
            // “DM Sans” reads better than “DMSans-Regular”.
            if n.name.contains(' ') && !m.name.contains(' ') {
                m.name.clone_from(&n.name);
            }
            m.embedded |= n.embedded;
            m.italic |= n.italic;
            m.fixed |= n.fixed;
            m.weight = m.weight.or(n.weight);
            m.ps = m.ps.take().or_else(|| n.ps.clone());
            if m.version.is_empty() {
                m.version.clone_from(&n.version);
            }
            if m.panose.is_empty() {
                m.panose.clone_from(&n.panose);
            }
            if n.letters.len() > m.letters.len() {
                m.letters.clone_from(&n.letters);
            }
            if n.words.len() > m.words.len() {
                m.words.clone_from(&n.words);
            }
        }
    }
    // A native InDesign file names whole families. Where another file names the styles, they say more.
    let named: HashSet<String> = out.keys().filter_map(|k| Some(k.split_once(' ')?.0.to_string())).collect();
    out.retain(|k, w| !(named.contains(k) && w.files.iter().all(|i| files[*i].kind == NATIVE)));
    out.into_values().collect()
}

/// Finds fonts by family and style, whatever punctuation a program uses.
struct Shelf<'a> {
    style: HashMap<(String, String), Vec<&'a Arc<Entry>>>,
    family: HashMap<String, Vec<&'a Arc<Entry>>>,
}
impl<'a> Shelf<'a> {
    fn new(all: impl Iterator<Item = &'a Arc<Entry>>) -> Self {
        let (mut style, mut family): (HashMap<_, Vec<_>>, HashMap<_, Vec<_>>) = Default::default();
        for e in all {
            let m = &e.meta;
            let names = [kin::split(&m.ps_name), kin::split(&m.full_name), kin::split(&format!("{} {}", m.family, m.style))];
            for k in names.into_iter().collect::<HashSet<_>>() {
                style.entry(k).or_default().push(e);
            }
            for k in HashSet::from([key(&m.family), key(&m.gdi_family), kin::split(&m.family).0]) {
                family.entry(k).or_default().push(e);
            }
        }
        Self { style, family }
    }
    /// Fonts that are the wanted one, and otherwise the styles that are here.
    fn find(&self, w: &Wanted) -> (Vec<&'a Arc<Entry>>, Vec<String>) {
        let (f, s) = w.key.split_once(' ').map_or((w.key.clone(), String::new()), |(f, s)| (f.into(), s.into()));
        let all = self.family.get(&f).cloned().unwrap_or_default();
        if s.is_empty() && w.whole && !all.is_empty() {
            return (all, vec![]);
        }
        if let Some(v) = self.style.get(&(f, s.clone())) {
            return (v.clone(), vec![]);
        }
        let italic = s.split(' ').any(|x| x == "italic");
        let axis = |e: &Entry| match kin::weight(&s) {
            Some(w) => e.meta.axes.iter().any(|a| a.tag == "wght" && a.min <= f32::from(w) && f32::from(w) <= a.max),
            None => !e.meta.axes.is_empty() && !s.contains("condensed"),
        };
        let variable: Vec<_> = all
            .iter()
            .copied()
            .filter(|e| axis(e) && (e.meta.italic == italic || e.meta.axes.iter().any(|a| a.tag == "ital" || a.tag == "slnt")))
            .collect();
        if !variable.is_empty() {
            return (variable, vec![]);
        }
        let near: BTreeSet<String> = all.iter().map(|e| e.meta.style.clone()).collect();
        (vec![], near.into_iter().take(12).collect())
    }
}

/// The kind of letter ten PANOSE numbers describe.
fn described(n: &Need) -> (Option<Class>, u16, bool) {
    let p = |i: usize| n.panose.get(i).copied().unwrap_or(0);
    let class = match (p(0), p(1), p(3)) {
        (2, _, 9) => Some(Class::Mono),
        (2, 11..=15, _) => Some(Class::Sans),
        (2, 6 | 7, _) => Some(Class::Slab),
        (2, 2..=10, _) => Some(Class::Serif),
        (3, ..) => Some(Class::Script),
        _ => n.fixed.then_some(Class::Mono),
    };
    let weight = kin::weight(&need_key(n)).or(n.weight).unwrap_or(match p(2) {
        2 => 100,
        3 => 300,
        6 => 500,
        7 => 600,
        8 => 700,
        9 => 800,
        10 | 11 => 900,
        _ => 400,
    });
    (class, weight, n.italic || need_key(n).contains("italic"))
}

/// How good a stand-in is. Shape counts most, then keeping the text's length.
fn score(a: &Alike) -> f32 {
    let kept = if a.same_widths { 8.0 } else { 0.0 };
    a.shape.unwrap_or(0.0) + kept - a.longer.unwrap_or(0.0).abs().min(25.0) * 0.5 - 4.0 * a.lacks.chars().count().min(10) as f32
}

impl Library {
    pub fn job(&self, id: i64) -> Result<Job> {
        let row: Option<(String, String)> = self
            .db
            .with()
            .query_row("SELECT name, data FROM jobs WHERE id=?", [id], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        let (name, raw) = row.ok_or_else(|| AppError::input("That job is no longer here."))?;
        Ok(Job { id, name, data: serde_json::from_str(&raw)? })
    }

    pub fn all_jobs(&self) -> Result<Vec<Job>> {
        let c = self.db.with();
        let mut s = c.prepare("SELECT id, name, data FROM jobs ORDER BY id DESC")?;
        let rows: Vec<(i64, String, String)> =
            s.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(rows
            .into_iter()
            .filter_map(|(id, name, raw)| Some(Job { id, name, data: serde_json::from_str(&raw).ok()? }))
            .collect())
    }

    pub fn put_job(&self, j: &Job) -> Result<()> {
        self.db.with().execute(
            "INSERT INTO jobs(id, name, data) VALUES(?1,?2,?3) ON CONFLICT(id) DO UPDATE SET name=?2, data=?3",
            params![j.id, j.name, serde_json::to_string(&j.data)?],
        )?;
        Ok(())
    }

    pub fn new_job(&self, name: &str, sample: bool) -> Result<i64> {
        let jobs = self.all_jobs()?;
        if let Some(j) = jobs.iter().find(|j| sample && j.data.sample) {
            return Ok(j.id);
        }
        let data = Data { sample, made: now(), uses: BTreeSet::from([Use::Pdf]), ..Data::default() };
        let c = self.db.with();
        c.execute("INSERT INTO jobs(name, data) VALUES(?,?)", params![name, serde_json::to_string(&data)?])?;
        Ok(c.last_insert_rowid())
    }

    pub fn job_rows(&self) -> Result<Vec<JobRow>> {
        let jobs = self.all_jobs()?;
        let c = self.read();
        let shelf = Shelf::new(c.entries.values());
        Ok(jobs
            .into_iter()
            .map(|j| {
                let w = wanted(&j.data.files);
                JobRow {
                    missing: w.iter().filter(|w| !j.data.swaps.contains_key(&w.key) && shelf.find(w).0.is_empty()).count(),
                    fonts: w.len(),
                    files: j.data.files.len(),
                    id: j.id,
                    name: j.name,
                    client: j.data.client,
                    ready: j.data.ready,
                    sample: j.data.sample,
                }
            })
            .collect())
    }

    pub fn owned(&self) -> Result<HashMap<String, Owned>> {
        Ok(self
            .db
            .pairs("SELECT family, data FROM licences")?
            .into_iter()
            .filter_map(|(f, d)| Some((f, serde_json::from_str(&d).ok()?)))
            .collect())
    }

    /// The font that stands for an ask now: the chosen stand-in, or the one of that name.
    fn chosen(&self, j: &Job, w: &Wanted, found: &[&Arc<Entry>], all: &HashMap<String, Arc<Entry>>) -> Option<Arc<Entry>> {
        match j.data.swaps.get(&w.key) {
            Some(s) => all.get(&s.ident).cloned(),
            None => found
                .iter()
                .min_by_key(|e| (e.meta.italic != w.need.italic, e.meta.weight.abs_diff(described(&w.need).1), e.origin != Origin::Windows))
                .map(|e| Arc::clone(e)),
        }
    }

    pub fn view_job(&self, id: i64) -> Result<JobView> {
        let j = self.job(id)?;
        let owned = self.owned()?;
        let day = today();
        let c = self.read();
        let shelf = Shelf::new(c.entries.values());
        let by: HashMap<String, Arc<Entry>> = c.entries.values().map(|e| (ident(&e.meta), e.clone())).collect();
        let fresh = |x: &Candidate| Candidate { face: by.get(&x.ident).map(|e| e.id), ..x.clone() };
        let asks = wanted(&j.data.files)
            .into_iter()
            .map(|w| {
                let (hits, near) = shelf.find(&w);
                let mut seen = HashSet::new();
                let faces: Vec<i64> = hits
                    .iter()
                    .filter(|e| e.origin != Origin::Windows && seen.insert(ident(&e.meta)))
                    .map(|e| e.id)
                    .collect();
                let swap = j.data.swaps.get(&w.key).map(fresh);
                let status = if swap.is_some() {
                    Status::Swapped
                } else if hits.iter().any(|e| e.origin == Origin::Windows) {
                    Status::Windows
                } else if !faces.is_empty() && faces.iter().all(|i| c.marks.active.contains(i)) {
                    Status::On
                } else if !faces.is_empty() {
                    Status::Library
                } else {
                    Status::Missing
                };
                let used = self.chosen(&j, &w, &hits, &by);
                let mine = used.as_ref().map(|e| short_version(&e.meta.version)).unwrap_or_default();
                let theirs = Some(short_version(&w.need.version)).filter(|v| v != "unknown").unwrap_or_default();
                Ask {
                    rulings: used.as_ref().map_or_else(Vec::new, |e| {
                        let f = Facts {
                            licence: e.meta.licence,
                            embedding: e.meta.embedding,
                            windows: e.origin == Origin::Windows,
                            owned: owned.get(&e.family_key),
                            today: &day,
                        };
                        j.data.uses.iter().map(|u| rights::rule(*u, &f)).collect()
                    }),
                    versions: (swap.is_none() && !theirs.is_empty() && !mine.is_empty() && !same_version(&theirs, &mine))
                        .then_some((theirs, mine)),
                    family: used.as_ref().map(|e| e.family_key.clone()),
                    label: used.as_ref().map(|e| label(e)),
                    offer: (status == Status::Missing).then(|| j.data.offers.get(&w.key)?.first().map(fresh)).flatten(),
                    check: j.data.checks.get(&w.key).filter(|_| swap.is_none()).map(fresh),
                    letters: w.need.letters.len(),
                    shapes: w.need.letters.iter().filter(|l| !l.path.is_empty()).count(),
                    compared: j.data.offers.contains_key(&w.key),
                    words: w.need.words.chars().take(120).collect(),
                    embedded: w.need.embedded,
                    name: w.need.name.clone(),
                    key: w.key,
                    files: w.files,
                    status,
                    faces,
                    near,
                    swap,
                }
            })
            .collect();
        Ok(JobView {
            files: j
                .data
                .files
                .iter()
                .map(|f| FileView {
                    name: file_name(&f.path),
                    state: match mtime(Path::new(&f.path)) {
                        None => "gone",
                        Some(t) if t != f.mtime => "changed",
                        Some(_) => "same",
                    },
                    can_copy: crate::core::swap::can(&f.kind),
                    path: f.path.clone(),
                    kind: f.kind.clone(),
                    problem: f.problem.clone(),
                })
                .collect(),
            asks,
            id,
            name: j.name,
            client: j.data.client,
            sample: j.data.sample,
            ready: j.data.ready,
            uses: j.data.uses,
            handovers: j.data.handovers,
        })
    }

    pub fn job_detail(&self, id: i64, key: &str) -> Result<Detail> {
        let j = self.job(id)?;
        let w = wanted(&j.data.files).into_iter().find(|w| w.key == key);
        let need = w.ok_or_else(|| AppError::input("The job no longer asks for that font."))?.need;
        let c = self.read();
        let by: HashMap<String, i64> = c.entries.values().map(|e| (ident(&e.meta), e.id)).collect();
        Ok(Detail {
            offers: j
                .data
                .offers
                .get(key)
                .into_iter()
                .flatten()
                .map(|o| Candidate { face: by.get(&o.ident).copied(), ..o.clone() })
                .collect(),
            source: j
                .data
                .files
                .iter()
                .find(|f| f.needs.iter().any(|n| !n.letters.is_empty() && need_key(n) == key))
                .map(|f| file_name(&f.path)),
            letters: need.letters,
            words: need.words,
        })
    }

    /// Reads files into a job. A file that is already in the job is read again.
    /// Returns how many were read, which is fewer when somebody pressed Stop.
    pub fn job_files(&self, id: i64, paths: &[PathBuf]) -> Result<usize> {
        let _turn = self.matching.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        self.halt.store(false, Ordering::Relaxed);
        let mut read_now = Vec::new();
        for p in paths.iter().take(200) {
            if self.halt.load(Ordering::Relaxed) {
                break;
            }
            let read: std::result::Result<docs::DocFonts, _> =
                self.pool.typed(&Request::Document { path: p.clone() }, Duration::from_secs(90));
            let mut f = JobFile { path: p.to_string_lossy().into_owned(), mtime: mtime(p).unwrap_or(0), ..JobFile::default() };
            match read {
                Err(crate::worker::Failure::Died(_)) => {
                    f.problem = Some("This file is damaged in a way that stops it from being read.".into());
                }
                Err(e) => f.problem = Some(e.text().into()),
                Ok(d) => (f.kind, f.needs) = (d.kind, d.needs),
            }
            read_now.push(f);
        }
        let count = read_now.len();
        // Read again now, because the job may have been changed by hand meanwhile.
        let mut j = self.job(id)?;
        for f in read_now {
            match j.data.files.iter_mut().find(|x| x.path.eq_ignore_ascii_case(&f.path)) {
                Some(old) => *old = f,
                None => j.data.files.push(f),
            }
        }
        self.put_job(&j)?;
        self.look_for(id, None)?;
        Ok(count)
    }

    /// Looks for stand-ins again, for one font or for all.
    pub fn job_match(&self, id: i64, only: Option<&str>) -> Result<()> {
        let _turn = self.matching.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        self.halt.store(false, Ordering::Relaxed);
        self.look_for(id, only)
    }

    fn look_for(&self, id: i64, only: Option<&str>) -> Result<()> {
        let j = self.job(id)?;
        let want = wanted(&j.data.files);
        let (mut offers, mut checks) = (BTreeMap::new(), BTreeMap::new());
        for w in want.iter().filter(|w| only.is_none_or(|o| o == w.key)) {
            if self.halt.load(Ordering::Relaxed) {
                break;
            }
            let hit = {
                let c = self.read();
                let shelf = Shelf::new(c.entries.values());
                let found = shelf.find(w).0;
                self.chosen(&Job { data: Data::default(), ..j.clone() }, w, &found, &HashMap::new())
            };
            match hit {
                None => {
                    offers.insert(w.key.clone(), self.offers(&w.need)?);
                }
                Some(e) if w.need.letters.iter().any(|l| !l.path.is_empty()) => {
                    if let Some(a) = self.compare(std::slice::from_ref(&e), &w.need.letters)?.pop().flatten() {
                        checks.insert(w.key.clone(), candidate(&e, a, String::new()));
                    }
                }
                Some(_) => {}
            }
        }
        // The job may have been changed by hand while letters were compared.
        let mut j = self.job(id)?;
        let keys: HashSet<&String> = want.iter().map(|w| &w.key).collect();
        if only.is_none() {
            j.data.offers.clear();
            j.data.checks.clear();
        }
        j.data.offers.extend(offers);
        j.data.checks.extend(checks);
        j.data.swaps.retain(|k, _| keys.contains(k));
        self.put_job(&j)
    }

    fn compare(&self, fonts: &[Arc<Entry>], letters: &[Letter]) -> Result<Vec<Option<Alike>>> {
        let ask = |set: &[Arc<Entry>]| {
            let fonts = set.iter().map(|e| (PathBuf::from(&e.path), e.meta.index)).collect();
            self.pool.typed::<Vec<Option<Alike>>>(&Request::Compare { fonts, letters: letters.to_vec() }, Duration::from_secs(60))
        };
        let size = fonts.len().div_ceil(4).max(1);
        std::thread::scope(|s| {
            let runs: Vec<_> = fonts.chunks(size).map(|set| (set, s.spawn(move || ask(set)))).collect();
            let mut out = Vec::new();
            for (set, r) in runs {
                match r.join().unwrap_or_else(|_| Err(crate::worker::Failure::Refused(String::new()))) {
                    Ok(v) if v.len() == set.len() => out.extend(v),
                    // One bad font must not hide the others.
                    _ => out.extend(set.iter().map(|e| ask(std::slice::from_ref(e)).ok()?.pop()?)),
                }
            }
            Ok(out)
        })
    }

    /// The closest fonts in the library: every font by its widths, then the best by shape.
    pub fn offers(&self, need: &Need) -> Result<Vec<Candidate>> {
        let (class, weight, italic) = described(need);
        let family = kin::split(&need.name).0;
        let kin = kin::of(&family);
        let shaped = need.letters.iter().any(|l| !l.path.is_empty());
        let known = need.letters.iter().filter(|l| l.adv > 0.0).count() >= 5;
        let mut ranked: Vec<(f32, Arc<Entry>)> = {
            let c = self.read();
            let mut seen = HashSet::new();
            c.entries.values()
                .filter(|e| !e.meta.print.is_empty() && !e.meta.problems.iter().any(|p| p.severity == Severity::Damaged))
                .filter(|e| seen.insert(ident(&e.meta)))
                .filter_map(|e| {
                    let relative = kin.iter().position(|k| *k == key(&e.meta.family) || *k == kin::split(&e.meta.family).0);
                    let mut d = if known {
                        far(&need.letters, &e.meta.print)?
                    } else {
                        // Without letters only a relative or the same kind of design is worth showing.
                        let same = class.is_some_and(|k| k == c.marks.class(e));
                        if relative.is_none() && !same {
                            return None;
                        }
                        40.0
                    };
                    let wide = e.meta.axes.iter().find(|a| a.tag == "wght");
                    let reach = wide.map_or(f32::from(e.meta.weight), |a| f32::from(weight).clamp(a.min, a.max));
                    d += (reach - f32::from(weight)).abs() / if known { 60.0 } else { 20.0 };
                    d += if e.meta.italic == italic { 0.0 } else { 18.0 };
                    if let Some(p) = relative {
                        d -= 60.0 - p as f32;
                    }
                    Some((d, e.clone()))
                })
                .collect()
        };
        ranked.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut per: HashMap<String, usize> = HashMap::new();
        ranked.retain(|(_, e)| {
            let n = per.entry(e.family_key.clone()).or_default();
            *n += 1;
            *n <= 4
        });
        ranked.truncate(if known { CLOSE_LOOK } else { SHOWN * 2 });
        // Without letters from a proof, the words still show which characters are needed.
        let letters: Vec<Letter> = if known {
            need.letters.clone()
        } else {
            let set: BTreeSet<char> = need.words.chars().filter(|c| !c.is_whitespace()).collect();
            set.into_iter().map(|c| Letter { c, n: 1, adv: 0.0, path: String::new() }).collect()
        };
        let fonts: Vec<Arc<Entry>> = ranked.into_iter().map(|r| r.1).collect();
        let found = self.compare(&fonts, &letters)?;
        let mut out: Vec<Candidate> = fonts
            .iter()
            .zip(found)
            .filter_map(|(e, a)| {
                let relative = kin.contains(&key(&e.meta.family).as_str());
                let why = match (relative, shaped, class) {
                    (true, ..) => "A related design, often used in its place.".into(),
                    (_, true, _) => String::new(),
                    (_, _, Some(k)) => format!("The same kind of design: {}.", kind_word(k)),
                    _ => "Similar letter widths.".into(),
                };
                Some(candidate(e, a?, why))
            })
            .collect();
        if known {
            out.sort_by(|a, b| score(&b.alike).total_cmp(&score(&a.alike)));
        } else {
            out.sort_by_key(|c| c.alike.lacks.chars().count());
        }
        // Two styles of one family are enough, so the list shows real choices.
        let mut per: HashMap<String, usize> = HashMap::new();
        let of: HashMap<String, String> = fonts.iter().map(|e| (ident(&e.meta), e.family_key.clone())).collect();
        out.retain(|c| {
            let n = per.entry(of.get(&c.ident).cloned().unwrap_or_default()).or_default();
            *n += 1;
            *n <= 2
        });
        out.truncate(SHOWN);
        Ok(out)
    }

    /// Chooses a stand-in, or none. Returns the one before, for undo.
    pub fn job_swap(&self, id: i64, key: &str, face: Option<i64>, was: Option<Candidate>) -> Result<Option<Candidate>> {
        let next = match (face, was) {
            (Some(f), _) => {
                let e = self.entry(f)?;
                let own = ident(&e.meta);
                let known = self.job(id)?.data.offers.get(key).into_iter().flatten().find(|o| o.ident == own).cloned();
                Some(match known {
                    Some(k) => k,
                    None => {
                        let need = wanted(&self.job(id)?.data.files).into_iter().find(|w| w.key == key).map(|w| w.need);
                        let a = need.map(|n| self.compare(std::slice::from_ref(&e), &n.letters)).transpose()?.and_then(|mut v| v.pop().flatten());
                        candidate(&e, a.unwrap_or(Alike { shape: None, longer: None, same_widths: false, size: None, lacks: String::new(), wght: None }), "Chosen by you.".into())
                    }
                })
            }
            (None, w) => w,
        };
        let mut j = self.job(id)?;
        let old = match next {
            Some(n) => j.data.swaps.insert(key.to_string(), n),
            None => j.data.swaps.remove(key),
        };
        self.put_job(&j)?;
        Ok(old)
    }

    /// Chooses the closest font for everything still missing. Styles of one family get
    /// styles of one family. Returns the fonts that now have a stand-in, for undo.
    pub fn job_fill(&self, id: i64) -> Result<Vec<String>> {
        let v = self.view_job(id)?;
        let mut j = self.job(id)?;
        let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for a in v.asks.iter().filter(|a| a.status == Status::Missing) {
            let root = a.key.split(' ').next().unwrap_or_default().to_string();
            groups.entry(root).or_default().push(a.key.clone());
        }
        let mut done = Vec::new();
        for keys in groups.values() {
            let offers: Vec<&Vec<Candidate>> = keys.iter().filter_map(|k| j.data.offers.get(k)).filter(|o| !o.is_empty()).collect();
            let best = |list: &[Candidate], family: &str| {
                list.iter().filter(|c| c.family == family).map(|c| score(&c.alike)).fold(None, |m: Option<f32>, s| Some(m.map_or(s, |m| m.max(s))))
            };
            let families: BTreeSet<&str> = offers.iter().flat_map(|o| o.iter().map(|c| c.family.as_str())).collect();
            let winner = families
                .into_iter()
                .map(|f| (offers.iter().map(|o| best(o, f).unwrap_or(0.0)).sum::<f32>(), f))
                .max_by(|a, b| a.0.total_cmp(&b.0).then_with(|| b.1.cmp(a.1)))
                .map(|w| w.1.to_string());
            for k in keys {
                let Some(list) = j.data.offers.get(k) else { continue };
                let pick = list.iter().find(|c| Some(&c.family) == winner.as_ref()).or(list.first()).cloned();
                if let Some(c) = pick {
                    j.data.swaps.insert(k.clone(), c);
                    done.push(k.clone());
                }
            }
        }
        self.put_job(&j)?;
        Ok(done)
    }

    /// Everything the job needs that is in the library and off.
    fn job_faces(&self, j: &Job) -> Vec<Arc<Entry>> {
        let c = self.read();
        let shelf = Shelf::new(c.entries.values());
        let by: HashMap<String, &Arc<Entry>> = c.entries.values().map(|e| (ident(&e.meta), e)).collect();
        let mut out: Vec<Arc<Entry>> = Vec::new();
        for w in wanted(&j.data.files) {
            if let Some(s) = j.data.swaps.get(&w.key) {
                out.extend(by.get(&s.ident).map(|e| Arc::clone(e)));
                continue;
            }
            let hits = shelf.find(&w).0;
            // A font Windows already has needs no help.
            if hits.iter().any(|e| e.origin == Origin::Windows) {
                continue;
            }
            out.extend(hits.into_iter().cloned());
        }
        let mut seen = HashSet::new();
        out.retain(|e| e.origin != Origin::Windows && seen.insert(ident(&e.meta)));
        out
    }

    pub fn job_ready(&self, id: i64) -> Result<Switched> {
        let mut j = self.job(id)?;
        let faces = self.job_faces(&j);
        let done = self.activate(&faces.iter().map(|e| e.id).collect::<Vec<_>>(), false)?;
        let on: HashSet<i64> = done.changed.iter().copied().collect();
        for e in faces.iter().filter(|e| on.contains(&e.id)) {
            let k = active_key(e);
            if !j.data.on.contains(&k) {
                j.data.on.push(k);
            }
        }
        j.data.ready = true;
        self.put_job(&j)?;
        Ok(done)
    }

    /// Turns off what this job turned on, except fonts another open job still uses.
    pub fn job_away(&self, id: i64) -> Result<Switched> {
        let mut j = self.job(id)?;
        let others: HashSet<String> = self
            .all_jobs()?
            .iter()
            .filter(|o| o.id != id && o.data.ready)
            .flat_map(|o| self.job_faces(o))
            .map(|e| active_key(&e))
            .collect();
        let (off, pass): (Vec<String>, Vec<String>) = j.data.on.drain(..).partition(|k| !others.contains(k));
        let ids: Vec<i64> = {
            let c = self.read();
            c.entries.values().filter(|e| off.contains(&active_key(e))).map(|e| e.id).collect()
        };
        let done = self.deactivate(&ids)?;
        j.data.ready = false;
        self.put_job(&j)?;
        // The other job takes over, so the font goes off when that one is put away.
        for mut o in self.all_jobs()?.into_iter().filter(|o| o.id != id && o.data.ready) {
            let mine: HashSet<String> = self.job_faces(&o).iter().map(|e| active_key(e)).collect();
            let more: Vec<String> = pass.iter().filter(|k| mine.contains(*k) && !o.data.on.contains(k)).cloned().collect();
            if !more.is_empty() {
                o.data.on.extend(more);
                self.put_job(&o)?;
            }
        }
        Ok(done)
    }

    /// The font file, or one font taken out of a collection.
    pub(super) fn font_bytes(&self, e: &Entry) -> Result<Vec<u8>> {
        if e.format != crate::core::sfnt::Format::Ttc {
            return Ok(std::fs::read(&e.path)?);
        }
        let r = Request::Standalone { path: e.path.clone().into(), index: e.meta.index };
        Ok(self.pool.call(&r, PATIENCE).map_err(|f| unreadable(&f))?.1)
    }

    /// Asks with the fonts that serve each, the main one first, for the handover.
    pub(super) fn job_fonts(&self, j: &Job) -> Vec<(String, String, Vec<Arc<Entry>>)> {
        let c = self.read();
        let shelf = Shelf::new(c.entries.values());
        let by: HashMap<String, Arc<Entry>> = c.entries.values().map(|e| (ident(&e.meta), e.clone())).collect();
        wanted(&j.data.files)
            .into_iter()
            .map(|w| {
                let hits = shelf.find(&w).0;
                let main = self.chosen(j, &w, &hits, &by);
                let mut all: Vec<Arc<Entry>> = main.into_iter().collect();
                // A Word file that names a family may use its italic too.
                if w.whole && !j.data.swaps.contains_key(&w.key) {
                    for e in hits {
                        if all.iter().all(|a| ident(&a.meta) != ident(&e.meta)) {
                            all.push(Arc::clone(e));
                        }
                    }
                }
                (w.key, w.need.name, all)
            })
            .collect()
    }
    pub(super) fn job_words(j: &Job) -> HashMap<String, String> {
        wanted(&j.data.files).into_iter().map(|w| (w.key, w.need.words)).collect()
    }
}

fn candidate(e: &Entry, alike: Alike, why: String) -> Candidate {
    Candidate { ident: ident(&e.meta), label: label(e), family: e.family_key.clone(), face: Some(e.id), alike, why }
}

fn kind_word(k: Class) -> &'static str {
    match k {
        Class::Sans => "sans serif",
        Class::Serif => "serif",
        Class::Slab => "slab serif",
        Class::Mono => "one width for every letter",
        Class::Script => "script",
        _ => "display",
    }
}

pub fn file_name(p: &str) -> String {
    Path::new(p).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// `2.068` and `2.68` differ, `1.0` and `1.000` do not.
fn same_version(a: &str, b: &str) -> bool {
    let n = |s: &str| {
        let (x, y) = s.split_once('.').unwrap_or((s, ""));
        (x.trim_start_matches('0').to_string(), y.trim_end_matches('0').to_string())
    };
    n(a) == n(b)
}

/// Shown in the report beside each font.
pub fn licence_word(l: Licence) -> &'static str {
    match l {
        Licence::Ofl => "Open Font License",
        Licence::Apache => "Apache License",
        Licence::Free => "Free licence with its own terms",
        Licence::Commercial => "Commercial licence",
        Licence::Unknown => "No licence stated in the font",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_font_from_many_files_is_one_line() {
        let need = |n: &str, w: &str| Need { words: w.into(), ..Need::new(n) };
        let mut proof = need("DMSans-Regular", "Hello");
        proof.letters = vec![Letter { c: 'H', n: 1, adv: 0.7, path: "M0 0Z".into() }];
        let files = [
            JobFile { kind: "Word document".into(), needs: vec![need("DM Sans", "Hello there")], ..JobFile::default() },
            JobFile { kind: "PDF".into(), needs: vec![proof, need("DMSans-Bold", "Title")], ..JobFile::default() },
        ];
        let w = wanted(&files);
        assert_eq!(w.iter().map(|w| (w.key.as_str(), w.need.name.as_str(), w.files.len())).collect::<Vec<_>>(), [
            ("dmsans", "DM Sans", 2),
            ("dmsans bold", "DMSans-Bold", 1)
        ]);
        let native = JobFile { kind: NATIVE.into(), needs: vec![need("DM Sans", "")], ..JobFile::default() };
        let styled = JobFile { kind: "PDF".into(), needs: vec![need("DMSans-Bold", "")], ..JobFile::default() };
        assert_eq!(wanted(&[native.clone(), styled]).len(), 1);
        assert_eq!(wanted(&[native]).len(), 1);
        assert_eq!((w[0].need.letters.len(), w[0].need.words.as_str()), (1, "Hello there"));
    }

    #[test]
    fn versions_and_dates() {
        assert!(same_version("1.0", "1.000") && !same_version("2.068", "2.68"));
        let t = today();
        assert!(t.len() == 10 && t.as_str() > "2026-01-01", "{t}");
    }
}
