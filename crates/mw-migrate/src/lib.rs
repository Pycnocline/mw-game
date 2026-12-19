//! Upgrade a closed, exclusively held save. Call recover before handing it to a store.
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556
mod codec;
mod dirfs;
mod journal;
pub mod layout;
mod memory;
pub mod open;
mod plan;
mod registry;
mod transaction;
pub mod upgrade;
pub use dirfs::DirFs;
pub use journal::recover;
pub use layout::{needs_layout_upgrade, upgrade_layout, LayoutReport};
pub use memory::MemFs;
pub use open::{open_or_upgrade, OpenError, OpenedSave, SaveLock, LOCK_FILE};
pub use plan::probe;
pub use registry::*;
pub use transaction::migrate;
pub use upgrade::{needs_upgrade, upgrade_dir};

use mw_save::SaveError;
use std::collections::BTreeMap;
pub trait SaveFs {
    fn list(&self) -> Result<Vec<String>, SaveError>;
    fn read(&self, name: &str) -> Result<Vec<u8>, SaveError>;
    /// 返回文件字节数；不存在返回 `None`。默认读取文件后取长度，目录实现可覆写为只查元数据。
    fn len(&self, name: &str) -> Result<Option<u64>, SaveError> {
        match self.read(name) {
            Ok(bytes) => Ok(Some(bytes.len() as u64)),
            Err(SaveError::Io(e)) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }
    fn write_atomic(&mut self, name: &str, bytes: &[u8]) -> Result<(), SaveError>;
    fn rename(&mut self, from: &str, to: &str) -> Result<(), SaveError>;
    fn remove(&mut self, name: &str) -> Result<(), SaveError>;
}

#[derive(Debug)]
pub enum MigrateError {
    Save(SaveError),
    Duplicate,
    NoPath { scope: Scope, at: u32 },
    BadOutput,
    InvalidJournal,
    InvalidBackup,
}
impl From<SaveError> for MigrateError {
    fn from(e: SaveError) -> Self {
        Self::Save(e)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Targets {
    pub meta: u32,
    pub region: u32,
    pub states: BTreeMap<String, u32>,
}
pub fn current_targets() -> Targets {
    Targets {
        meta: mw_save::FORMAT_VERSION,
        region: 1,
        // `machines` / `power-blocks` 首四字节是条目数量，`fluid-fields` 井口存档首八字节是 `now_ms`，
        // 均不含单字节版本号；校验和仍由探测阶段统一检查，需要按域迁移时由宿主显式填入 `states`。
        states: BTreeMap::new(),
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileKind {
    Meta,
    Region,
    State(String),
    Backup,
    Quarantined,
    Journal,
    Lock,
    Unknown,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileProbe {
    pub name: String,
    pub kind: FileKind,
    pub version: Option<u32>,
    pub checksum_ok: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probe {
    pub files: Vec<FileProbe>,
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum CorruptPolicy {
    #[default]
    Quarantine,
    Abort,
}
#[derive(Debug, Clone)]
pub struct Options {
    pub stamp: u64,
    pub keep_backups: usize,
    pub corrupt: CorruptPolicy,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            stamp: 0,
            keep_backups: 3,
            corrupt: CorruptPolicy::Quarantine,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    NoOp,
    Migrated,
    RolledBack(String),
    Refused(Refusal),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    TooNew {
        name: String,
        found: u32,
        supported: u32,
    },
    NoPath {
        scope: Scope,
        at: u32,
    },
    MetaCorrupt(String),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub outcome: Outcome,
    pub backup: Option<String>,
    pub migrated: Vec<String>,
    pub quarantined: Vec<String>,
    pub steps_applied: usize,
    /// A retained journal must be recovered before the save can be opened.
    pub recovery_required: bool,
    /// Deleting an obsolete backup is separate from the committed transaction.
    pub cleanup_warning: Option<String>,
}
impl Report {
    fn new(outcome: Outcome) -> Self {
        Self {
            outcome,
            backup: None,
            migrated: vec![],
            quarantined: vec![],
            steps_applied: 0,
            recovery_required: false,
            cleanup_warning: None,
        }
    }
}
