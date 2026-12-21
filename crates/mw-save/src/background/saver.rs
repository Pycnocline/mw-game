//! 主线程侧协调者：暂存改动、非阻塞交接、等落盘、失败重试与背压。

use super::batch::{Committed, Receipt, SaveBatch};
use super::dims::DimStage;
use super::pending::Pending;
use super::reader::RegionReader;
use super::writer::SaveWriter;
use crate::error::SaveError;
use crate::generation::{DirIo, GenStore, SaveIo};
use mw_world::{BlockId, Chunk, ChunkPos};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

/// 背压阈值，先到为准。
#[derive(Clone, Copy, Debug)]
pub struct SaveLimits {
    pub soft_chunks: usize,
    pub soft_bytes: usize,
    pub hard_chunks: usize,
    pub hard_bytes: usize,
}

impl Default for SaveLimits {
    fn default() -> Self {
        Self {
            soft_chunks: 8192,
            soft_bytes: 64 << 20,
            hard_chunks: 16384,
            hard_bytes: 128 << 20,
        }
    }
}

/// [`Saver::kick`] 的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kick {
    /// 没有待提交内容。
    Idle,
    /// 已交给写盘线程。
    Sent,
    /// 通道满，内容留在待提交表，下次合并重发。
    Busy,
}

/// 连续失败达到这个次数时 [`Saver::failing`] 为真，界面应明确提示。
pub const FAIL_WARN: u32 = 3;

pub struct Saver<Io: SaveIo + Send + 'static> {
    writer: SaveWriter<Io>,
    pending: Pending,
    domains: BTreeMap<String, (u64, Arc<[u8]>)>,
    removed: BTreeMap<String, u64>,
    pub(super) dims: DimStage,
    meta: Option<(u64, Arc<[u8]>)>,
    seq: u64,
    next_batch: u64,
    outstanding: usize,
    failures: u32,
    last_error: Option<String>,
    limits: SaveLimits,
    /// 最近一次成功提交的代号。
    pub last_generation: Option<u64>,
}

impl Saver<DirIo> {
    /// 在存档目录上起写盘线程。调用方须持有存档锁。
    pub fn open_dir(dir: &Path) -> Result<Self, SaveError> {
        Ok(Self::new(GenStore::open(DirIo::new(dir)?)?))
    }
}

impl<Io: SaveIo + Send + 'static> Saver<Io> {
    pub fn new(store: GenStore<Io>) -> Self {
        Self::with_unpin(store, Arc::new(AtomicBool::new(false)))
    }

    /// 同 [`Saver::new`]；`unpin` 置位后写盘线程解除开档巡检期间的钉住。
    pub fn with_unpin(store: GenStore<Io>, unpin: Arc<AtomicBool>) -> Self {
        Self {
            writer: SaveWriter::spawn_with_unpin(store, unpin),
            pending: Pending::new(),
            domains: BTreeMap::new(),
            removed: BTreeMap::new(),
            dims: DimStage::default(),
            meta: None,
            seq: 0,
            next_batch: 1,
            outstanding: 0,
            failures: 0,
            last_error: None,
            limits: SaveLimits::default(),
            last_generation: None,
        }
    }

    pub fn set_limits(&mut self, l: SaveLimits) {
        self.limits = l;
    }

    /// 读侧句柄：先查待提交表，再读最新已提交一代。`io` 须是同一目录的只读实例。
    pub fn reader(&self, io: Box<dyn SaveIo + Send + Sync>) -> RegionReader {
        RegionReader::new(self.pending.clone(), self.writer.snapshot(), io)
    }

    pub fn pending(&self) -> &Pending {
        &self.pending
    }

    /// 暂存一个脏区块（卸载或周期存档都走这里），返回序号。
    pub fn stage_chunk(&mut self, pos: ChunkPos, chunk: Arc<Chunk>) -> u64 {
        self.pending.insert(pos, chunk)
    }

    /// 暂存一个已序列化的状态域。
    pub fn stage_domain(&mut self, name: &str, bytes: Arc<[u8]>) {
        self.seq += 1;
        self.removed.remove(name);
        self.domains.insert(name.to_string(), (self.seq, bytes));
    }

    pub fn stage_remove_domain(&mut self, name: &str) {
        self.seq += 1;
        self.domains.remove(name);
        self.removed.insert(name.to_string(), self.seq);
    }

    pub fn stage_meta(&mut self, bytes: Arc<[u8]>) {
        self.seq += 1;
        self.meta = Some((self.seq, bytes));
    }

    /// 暂存但尚未提交的状态域：`Some(Some(字节))` 是待写入，`Some(None)` 是待删除，`None` 无暂存。
    pub fn staged_domain(&self, name: &str) -> Option<Option<Arc<[u8]>>> {
        if self.removed.contains_key(name) {
            return Some(None);
        }
        self.domains.get(name).map(|(_, b)| Some(Arc::clone(b)))
    }

    /// 最近一次已提交一代的清单。
    pub fn latest_manifest(&self) -> Option<Arc<crate::generation::Manifest>> {
        self.writer
            .snapshot()
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn has_work(&self) -> bool {
        !self.pending.is_empty()
            || !self.domains.is_empty()
            || !self.removed.is_empty()
            || self.meta.is_some()
            || !self.dims.is_empty()
    }

    fn build(&mut self, to_saved: &Arc<[BlockId]>, time_ms: u64) -> SaveBatch {
        let id = self.next_batch;
        self.next_batch += 1;
        SaveBatch {
            id,
            time_ms,
            meta: self.meta.clone(),
            domains: self
                .domains
                .iter()
                .map(|(n, (s, b))| (n.clone(), *s, Arc::clone(b)))
                .collect(),
            chunks: self.pending.snapshot(),
            to_saved: Arc::clone(to_saved),
            removed: self.removed.iter().map(|(n, s)| (n.clone(), *s)).collect(),
            dims: self.dims.build(),
        }
    }

    /// 非阻塞：把当前全部待提交内容交给写盘线程。通道满时什么都不丢，下次合并重发。
    pub fn kick(&mut self, to_saved: &Arc<[BlockId]>, time_ms: u64) -> Kick {
        self.poll();
        if !self.has_work() {
            return Kick::Idle;
        }
        let batch = self.build(to_saved, time_ms);
        match self.writer.try_submit(batch) {
            Ok(()) => {
                self.outstanding += 1;
                Kick::Sent
            }
            Err(_) => Kick::Busy,
        }
    }

    /// 收取已到的回执：成功只清序号相符的项，失败保留全部待提交内容等待重试。
    pub fn poll(&mut self) {
        while let Some(r) = self.writer.try_receipt() {
            self.handle(r);
        }
    }

    fn handle(&mut self, r: Receipt) {
        self.outstanding = self.outstanding.saturating_sub(1);
        match r.result {
            Ok(c) => self.ack(c),
            Err(e) => {
                self.failures += 1;
                self.last_error = Some(e);
            }
        }
    }

    fn ack(&mut self, c: Committed) {
        self.failures = 0;
        self.last_error = None;
        self.last_generation = Some(c.generation);
        self.pending.ack(&c.chunks);
        self.dims.ack(&c.dims);
        for (n, s) in &c.domains {
            if self.domains.get(n).is_some_and(|(cur, _)| cur == s) {
                self.domains.remove(n);
            }
        }
        for (n, s) in &c.removed {
            if self.removed.get(n) == Some(s) {
                self.removed.remove(n);
            }
        }
        if self.meta.as_ref().map(|m| m.0) == c.meta && c.meta.is_some() {
            self.meta = None;
        }
    }

    /// 阻塞直到当前全部待提交内容落盘（退出、返回标题、手动存档）。失败返回错误，内容仍保留。
    pub fn barrier(&mut self, to_saved: &Arc<[BlockId]>, time_ms: u64) -> Result<(), SaveError> {
        self.drain();
        if !self.has_work() {
            return Ok(());
        }
        let batch = self.build(to_saved, time_ms);
        if self.writer.submit_blocking(batch).is_err() {
            return Err(SaveError::Corrupt("写盘线程已退出".into()));
        }
        self.outstanding += 1;
        self.drain();
        match (&self.last_error, self.has_work()) {
            (Some(e), _) => Err(SaveError::Corrupt(e.clone())),
            (None, true) => Err(SaveError::Corrupt("仍有未提交内容".into())),
            (None, false) => Ok(()),
        }
    }

    fn drain(&mut self) {
        while self.outstanding > 0 {
            match self.writer.recv_receipt() {
                Some(r) => self.handle(r),
                None => {
                    self.outstanding = 0;
                    self.last_error = Some("写盘线程已退出".into());
                }
            }
        }
    }

    /// 待提交内容超过软上限：调用方应提前触发一次 [`Saver::kick`]。
    pub fn needs_early_kick(&self) -> bool {
        self.pending.len() >= self.limits.soft_chunks
            || self.pending.bytes() >= self.limits.soft_bytes
    }

    /// 超过硬上限且后台通道仍满载：应暂停卸载脏区块（留在内存、降低流式加载速率）。
    pub fn pause_evictions(&self) -> bool {
        self.outstanding >= 2
            && (self.pending.len() >= self.limits.hard_chunks
                || self.pending.bytes() >= self.limits.hard_bytes)
    }

    /// 连续失败次数。
    pub fn failures(&self) -> u32 {
        self.failures
    }

    /// 连续失败达到 [`FAIL_WARN`]，界面应提示“磁盘写入失败”。
    pub fn failing(&self) -> bool {
        self.failures >= FAIL_WARN
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// 在途批次数。
    pub fn outstanding(&self) -> usize {
        self.outstanding
    }

    /// 等排队批次写完并取回存储。
    pub fn finish(self) -> GenStore<Io> {
        self.writer.finish()
    }
}
