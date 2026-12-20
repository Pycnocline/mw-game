//! The writer: open with recovery, append, fsync.

use crate::error::JournalError;
use crate::frame::{self, corrupt, Step};
use crate::record::Record;
use crate::retention::SegmentInfo;
use crate::HEADER_LEN;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Default segment cap: 8 MiB.
pub const DEFAULT_SEGMENT_CAP: u64 = 8 * 1024 * 1024;

/// Tunables; mainly for tests.
#[derive(Clone, Copy, Debug)]
pub struct Config {
    /// A new segment starts when appending would push the active one past this size
    /// (a single oversize frame still gets a segment of its own).
    pub segment_cap: u64,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            segment_cap: DEFAULT_SEGMENT_CAP,
        }
    }
}

/// What [`Journal::open`] had to repair. Everything `None`/zero means a clean open.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recovery {
    /// Newest segment whose tail was cut: `(path, bytes removed, reason)`.
    pub truncated_tail: Option<(PathBuf, u64, String)>,
    /// Newest segment removed because even its header was incomplete.
    pub removed_segment: Option<PathBuf>,
}

/// Single-writer journal of one instance.
#[derive(Debug)]
pub struct Journal {
    pub(crate) jdir: PathBuf,
    pub(crate) instance: u64,
    cfg: Config,
    pub(crate) segments: Vec<SegmentInfo>,
    active: Option<File>,
    active_len: u64,
    next_seq: u64,
    recovery: Recovery,
}

pub(crate) fn seg_path(jdir: &Path, first: u64) -> PathBuf {
    jdir.join(format!("j-{first:016x}.mwj"))
}

pub(crate) fn sync_dir(dir: &Path) {
    if let Ok(d) = File::open(dir) {
        let _ = d.sync_all(); // not supported everywhere; best effort
    }
}

fn list(jdir: &Path) -> Result<Vec<(u64, PathBuf)>, JournalError> {
    let mut v = Vec::new();
    for e in fs::read_dir(jdir)? {
        let path = e?.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if let Some(hex) = name.strip_prefix("j-").and_then(|n| n.strip_suffix(".mwj")) {
            if hex.len() == 16 {
                if let Ok(first) = u64::from_str_radix(hex, 16) {
                    v.push((first, path));
                }
            }
        }
    }
    v.sort();
    Ok(v)
}

impl Journal {
    /// Open (creating `<dir>/journal`) with the default [`Config`].
    pub fn open(dir: &Path, instance: u64) -> Result<Journal, JournalError> {
        Self::open_with(dir, instance, Config::default())
    }

    /// Open, verify every record, repair a torn tail and position for appending.
    pub fn open_with(dir: &Path, instance: u64, cfg: Config) -> Result<Journal, JournalError> {
        let jdir = dir.join("journal");
        fs::create_dir_all(&jdir)?;
        let files = list(&jdir)?;
        let (mut segments, mut recovery, mut next) = (Vec::new(), Recovery::default(), None::<u64>);
        for (i, (first, path)) in files.iter().enumerate() {
            let is_last = i + 1 == files.len();
            let buf = fs::read(path)?;
            if is_last && buf.len() < HEADER_LEN && frame::header(instance).starts_with(&buf) {
                fs::remove_file(path)?;
                sync_dir(&jdir);
                recovery.removed_segment = Some(path.clone());
                next = Some(next.unwrap_or(*first));
                if next != Some(*first) {
                    return Err(corrupt(path, 0, "sequence gap before removed segment"));
                }
                break;
            }
            frame::check_header(&buf, path, instance)?;
            if next.is_some_and(|n| n != *first) {
                return Err(corrupt(
                    path,
                    0,
                    format!(
                        "sequence gap: expected {}, segment starts at {first}",
                        next.unwrap()
                    ),
                ));
            }
            let (mut pos, mut seq) = (HEADER_LEN, *first);
            loop {
                match frame::next(&buf, pos, path)? {
                    Step::Record(rec, end) => {
                        if rec.seq != seq {
                            return Err(corrupt(
                                path,
                                pos,
                                format!("seq {} where {seq} expected", rec.seq),
                            ));
                        }
                        (pos, seq) = (end, seq + 1);
                    }
                    Step::Eof => break,
                    Step::Torn(why) if is_last => {
                        let f = OpenOptions::new().write(true).open(path)?;
                        f.set_len(pos as u64)?;
                        f.sync_all()?;
                        recovery.truncated_tail =
                            Some((path.clone(), (buf.len() - pos) as u64, why.into()));
                        break;
                    }
                    Step::Torn(why) => return Err(corrupt(path, pos, why)),
                }
            }
            next = Some(seq);
            let last_seq = (seq > *first).then(|| seq - 1);
            segments.push(SegmentInfo {
                first_seq: *first,
                last_seq,
                path: path.clone(),
                bytes: pos as u64,
            });
        }
        let (mut active, mut active_len) = (None, 0);
        if let Some(s) = segments.last() {
            active = Some(OpenOptions::new().append(true).open(&s.path)?);
            active_len = s.bytes;
        }
        Ok(Journal {
            jdir,
            instance,
            cfg,
            segments,
            active,
            active_len,
            next_seq: next.unwrap_or(1),
            recovery,
        })
    }

    /// Append a record, assigning and returning its sequence number (the `seq`
    /// field of `rec` is ignored). Not durable until [`Journal::sync`].
    pub fn append(&mut self, rec: &Record) -> Result<u64, JournalError> {
        let seq = self.next_seq;
        let framed = frame::frame(&Record { seq, ..rec.clone() }.encode()?);
        if self.active.is_some()
            && self.active_len > HEADER_LEN as u64
            && self.active_len + framed.len() as u64 > self.cfg.segment_cap
        {
            self.sync()?; // the old segment must be durable before a newer one exists
            self.active = None;
        }
        if self.active.is_none() {
            self.create_segment(seq)?;
        }
        let f = self.active.as_mut().expect("active segment");
        if let Err(e) = f.write_all(&framed) {
            let _ = f.set_len(self.active_len); // drop a partial frame; open() would also cut it
            return Err(e.into());
        }
        self.active_len += framed.len() as u64;
        let last = self.segments.last_mut().expect("segment info");
        (last.last_seq, last.bytes) = (Some(seq), self.active_len);
        self.next_seq = seq + 1;
        Ok(seq)
    }

    fn create_segment(&mut self, first: u64) -> Result<(), JournalError> {
        let path = seg_path(&self.jdir, first);
        let mut f = OpenOptions::new()
            .create_new(true)
            .append(true)
            .open(&path)?;
        f.write_all(&frame::header(self.instance))?;
        f.sync_all()?;
        sync_dir(&self.jdir);
        self.segments.push(SegmentInfo {
            first_seq: first,
            last_seq: None,
            path,
            bytes: HEADER_LEN as u64,
        });
        (self.active, self.active_len) = (Some(f), HEADER_LEN as u64);
        Ok(())
    }

    /// fsync the active segment; records appended earlier are durable afterwards.
    pub fn sync(&mut self) -> Result<(), JournalError> {
        if let Some(f) = &self.active {
            f.sync_all()?;
        }
        Ok(())
    }

    /// Sequence number the next [`Journal::append`] will return.
    pub fn next_seq(&self) -> u64 {
        self.next_seq
    }

    /// Highest assigned sequence number, 0 if nothing was ever written here.
    pub fn last_seq(&self) -> u64 {
        self.next_seq - 1
    }

    /// Instance number recorded in segment headers.
    pub fn instance(&self) -> u64 {
        self.instance
    }

    /// Repairs done by the `open` that created this value.
    pub fn recovery(&self) -> &Recovery {
        &self.recovery
    }

    /// Known segments, oldest first; the last one is the active segment.
    pub fn segments(&self) -> &[SegmentInfo] {
        &self.segments
    }
}
