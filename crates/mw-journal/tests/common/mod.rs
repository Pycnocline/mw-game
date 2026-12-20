//! Shared helpers: scratch directory and record builders.
#![allow(dead_code)]

use mw_journal::{DomainStage, Handoff, Kind, Record};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

pub struct Scratch(PathBuf);

impl Scratch {
    pub fn new() -> Scratch {
        static N: AtomicU32 = AtomicU32::new(0);
        let p = std::env::temp_dir().join(format!(
            "mw-journal-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Scratch(p)
    }
    pub fn path(&self) -> &Path {
        &self.0
    }
    /// Segment files, oldest first.
    pub fn segments(&self) -> Vec<PathBuf> {
        let mut v: Vec<_> = std::fs::read_dir(self.0.join("journal"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        v.sort();
        v
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn rec(op: u64, payload: usize) -> Record {
    Record {
        kind: Kind::Applied,
        seq: 0,
        player: 7,
        op,
        now_ms: 1000 + op,
        handoff: Handoff::Pickup,
        pre: vec![("base:drops".into(), op), ("base:player".into(), op + 1)],
        domains: vec![DomainStage {
            name: "base:drops".into(),
            post_rev: op + 1,
            stage: vec![op as u8; payload],
        }],
        output: vec![1, 2, 3],
    }
}
