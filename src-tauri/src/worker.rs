// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Font and document files are read in separate helper processes. If a hostile file manages to
//! crash, hang or exhaust one, only that helper dies: the app marks the file as damaged and
//! starts a new helper. The helper is this same program started with `--worker`.
use crate::core::{alike, docs, meta, sfnt, shape, specimen, swap};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

pub const ARGUMENT: &str = "--worker";
const MAX_FRAME: u32 = 600 * 1024 * 1024;

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
#[expect(clippy::large_enum_variant, reason = "made one at a time and sent at once")]
pub enum Request {
    /// Everything the index keeps about a file.
    Index { path: PathBuf },
    /// The inspector's full sheet for one font.
    Sheet { path: PathBuf, index: u32 },
    Glyphs { path: PathBuf, index: u32, axes: Vec<(String, f32)>, start: u32, count: u32, find: String },
    /// One font as a plain OpenType file.
    Standalone { path: PathBuf, index: u32 },
    /// A copy with corrected checksums and table order.
    Rebuild { path: PathBuf, index: u32 },
    Specimen { spec: specimen::Spec, output: specimen::Output },
    Document { path: PathBuf },
    /// A copy of a client's document that names other fonts.
    Swap { path: PathBuf, names: std::collections::BTreeMap<String, String> },
    /// How close each font comes to the letters of a document.
    Compare { fonts: Vec<(PathBuf, u32)>, letters: Vec<alike::Letter> },
    /// Misbehaves on purpose, so tests can prove the app survives it.
    #[cfg(debug_assertions)]
    Misbehave { how: String },
}

#[derive(Serialize, Deserialize)]
enum Reply {
    Ok(Value),
    Err(String),
}

fn write_frame(w: &mut impl Write, b: &[u8]) -> std::io::Result<()> {
    w.write_all(&(b.len() as u32).to_le_bytes())?;
    w.write_all(b)
}

fn read_frame(r: &mut impl Read) -> std::io::Result<Vec<u8>> {
    let mut n = [0; 4];
    r.read_exact(&mut n)?;
    let n = u32::from_le_bytes(n);
    if n > MAX_FRAME {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    let mut out = Vec::new();
    r.take(u64::from(n)).read_to_end(&mut out)?;
    if out.len() != n as usize {
        return Err(std::io::ErrorKind::UnexpectedEof.into());
    }
    Ok(out)
}

/// The helper process: answers requests until its input closes.
pub fn serve() {
    #[cfg(unix)]
    crate::platform::limits::apply();
    // A panic is reported as a failed request, so its message is not needed.
    std::panic::set_hook(Box::new(|_| {}));
    let mut input = BufReader::new(std::io::stdin().lock());
    let mut output = BufWriter::new(std::io::stdout().lock());
    while let Ok(frame) = read_frame(&mut input) {
        let answer = std::panic::catch_unwind(|| {
            let request = serde_json::from_slice(&frame).map_err(|e| e.to_string())?;
            handle(request)
        })
        .unwrap_or_else(|_| Err("The file is damaged in a way that stops it from being read.".into()));
        let (reply, bytes) = match answer {
            Ok((v, b)) => (Reply::Ok(v), b),
            Err(e) => (Reply::Err(e), Vec::new()),
        };
        let Ok(head) = serde_json::to_vec(&reply) else { return };
        let sent = write_frame(&mut output, &head)
            .and_then(|()| write_frame(&mut output, &bytes))
            .and_then(|()| output.flush());
        if sent.is_err() {
            return;
        }
    }
}

fn load(path: &Path) -> Result<Vec<u8>, String> {
    let gone = |e: std::io::Error| match e.kind() {
        std::io::ErrorKind::NotFound => "The file is no longer there.".to_string(),
        std::io::ErrorKind::PermissionDenied => "Access to the file was refused.".into(),
        _ => format!("The file could not be read ({e})."),
    };
    let size = std::fs::metadata(path).map_err(gone)?.len();
    if size > sfnt::MAX_FILE {
        return Err("The file is larger than 256 MB, so it was not read.".into());
    }
    std::fs::read(path).map_err(gone)
}

fn stem(path: &Path) -> String {
    path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

fn plain(path: &Path) -> Result<meta::Bytes, String> {
    Ok(Arc::new(sfnt::unpack(load(path)?)?.1))
}

fn json(v: impl Serialize) -> Result<Value, String> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

fn handle(r: Request) -> Result<(Value, Vec<u8>), String> {
    match r {
        Request::Index { path } => Ok((json(meta::read_file(load(&path)?, &stem(&path)))?, vec![])),
        Request::Sheet { path, index } => Ok((json(meta::sheet(&plain(&path)?, index, &stem(&path))?)?, vec![])),
        Request::Glyphs { path, index, axes, start, count, find } => {
            let font = shape::variation(&meta::open(&plain(&path)?, index)?, &axes);
            Ok((json(meta::glyphs(&font, start, count, &find))?, vec![]))
        }
        Request::Standalone { path, index } => Ok((Value::Null, sfnt::standalone(load(&path)?, index)?)),
        Request::Rebuild { path, index } => Ok((Value::Null, sfnt::rebuild(&plain(&path)?, index)?)),
        Request::Swap { path, names } => Ok((Value::Null, swap::swap(&load(&path)?, &names)?)),
        Request::Compare { fonts, letters } => {
            let one = |(path, index): &(PathBuf, u32)| Some(alike::compare(&meta::open(&plain(path).ok()?, *index).ok()?, &letters));
            Ok((json(fonts.iter().map(one).collect::<Vec<_>>())?, vec![]))
        }
        Request::Specimen { spec, output } => {
            let made = specimen::make(&spec, &output)?;
            Ok((json(made.pages)?, made.bytes))
        }
        Request::Document { path } => Ok((json(docs::scan(&load(&path)?)?)?, vec![])),
        #[cfg(debug_assertions)]
        Request::Misbehave { how } => match how.as_str() {
            "panic" => panic!("asked to"),
            "hang" => loop {
                std::thread::sleep(Duration::from_secs(1));
            },
            "memory" => {
                let mut hog: Vec<Vec<u8>> = Vec::new();
                loop {
                    hog.push(vec![1; 64 * 1024 * 1024]);
                }
            }
            "overflow" => {
                #[allow(unconditional_recursion)]
                fn deep(n: u64) -> u64 {
                    let pad = [n; 64];
                    deep(n + 1) + std::hint::black_box(pad)[3]
                }
                Ok((json(deep(0))?, vec![]))
            }
            _ => std::process::abort(),
        },
    }
}

type Frames = std::io::Result<(Vec<u8>, Vec<u8>)>;

struct Helper {
    child: Child,
    input: ChildStdin,
    replies: Receiver<Frames>,
}

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// The helper answered that the file cannot be used.
    Refused(String),
    /// The helper crashed or took too long. The file is not safe.
    Died(String),
    /// Helpers cannot be started at all. Nothing is known about the file.
    Unavailable(String),
}

impl Failure {
    pub fn text(&self) -> &str {
        match self {
            Failure::Refused(s) | Failure::Died(s) | Failure::Unavailable(s) => s,
        }
    }
}

pub struct Pool {
    program: PathBuf,
    idle: Mutex<Vec<Helper>>,
    running: Mutex<usize>,
    freed: Condvar,
    /// True once the app is closing. Held while a helper is made, so none is left half made.
    closed: Mutex<bool>,
    limit: usize,
    #[cfg(windows)]
    job: Option<crate::platform::job::Job>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Pool {
    pub fn new(program: PathBuf, limit: usize) -> Self {
        Self {
            program,
            idle: Mutex::default(),
            running: Mutex::new(0),
            freed: Condvar::new(),
            closed: Mutex::new(false),
            limit: limit.max(1),
            #[cfg(windows)]
            job: crate::platform::job::Job::new(2 * 1024 * 1024 * 1024),
        }
    }

    pub fn limit(&self) -> usize {
        self.limit
    }

    fn start(&self) -> std::io::Result<Helper> {
        let mut c = Command::new(&self.program);
        c.arg(ARGUMENT)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            c.creation_flags(CREATE_NO_WINDOW);
        }
        let closed = lock(&self.closed);
        if *closed {
            return Err(std::io::Error::other("Typechest is closing"));
        }
        let mut child = c.spawn()?;
        #[cfg(windows)]
        if let Some(job) = &self.job {
            job.add(&child);
        }
        drop(closed);
        let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            return Err(std::io::ErrorKind::BrokenPipe.into());
        };
        let (send, replies) = channel();
        std::thread::spawn(move || {
            let mut r = BufReader::new(output);
            loop {
                let frames = read_frame(&mut r).and_then(|a| Ok((a, read_frame(&mut r)?)));
                let end = frames.is_err();
                if send.send(frames).is_err() || end {
                    return;
                }
            }
        });
        Ok(Helper { child, input, replies })
    }

    /// Runs one request. Blocks, so call it off the main thread.
    pub fn call(&self, request: &Request, patience: Duration) -> Result<(Value, Vec<u8>), Failure> {
        {
            let mut n = lock(&self.running);
            while *n >= self.limit {
                n = self.freed.wait(n).unwrap_or_else(PoisonError::into_inner);
            }
            *n += 1;
        }
        let out = self.exchange(request, patience);
        *lock(&self.running) -= 1;
        self.freed.notify_one();
        out
    }

    fn exchange(&self, request: &Request, patience: Duration) -> Result<(Value, Vec<u8>), Failure> {
        let body = serde_json::to_vec(request).map_err(|e| Failure::Refused(e.to_string()))?;
        let reused = lock(&self.idle).pop();
        let mut helper = match reused {
            Some(h) => h,
            None => self
                .start()
                .map_err(|e| Failure::Unavailable(format!("The font reader could not start ({e}).")))?,
        };
        let sent = write_frame(&mut helper.input, &body).and_then(|()| helper.input.flush());
        let reply = match sent {
            Ok(()) => helper.replies.recv_timeout(patience),
            Err(_) => Err(RecvTimeoutError::Disconnected),
        };
        match reply {
            Ok(Ok((head, bytes))) => {
                lock(&self.idle).push(helper);
                match serde_json::from_slice(&head) {
                    Ok(Reply::Ok(v)) => Ok((v, bytes)),
                    Ok(Reply::Err(e)) => Err(Failure::Refused(e)),
                    Err(e) => Err(Failure::Refused(e.to_string())),
                }
            }
            Err(RecvTimeoutError::Timeout) => Err(Failure::Died(
                "Reading this file never finished, so it was stopped.".into(),
            )),
            _ => Err(Failure::Died("This file crashed the font reader. Typechest itself was not affected.".into())),
        }
    }

    pub fn typed<T: serde::de::DeserializeOwned>(&self, request: &Request, patience: Duration) -> Result<T, Failure> {
        let (v, _) = self.call(request, patience)?;
        serde_json::from_value(v).map_err(|e| Failure::Refused(e.to_string()))
    }

    /// Waits for a helper that is being made, then lets no other start. Ending the app in the middle
    /// of that would leave a frozen process behind, which keeps the program file in use.
    pub fn close(&self) {
        *lock(&self.closed) = true;
    }

    /// Ends spare helpers so an idle app stays small.
    pub fn shrink(&self, keep: usize) {
        lock(&self.idle).truncate(keep);
    }
}
