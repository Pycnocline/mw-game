//! 写盘线程：独占代文件存储，收批次、编码区块、合并区域、提交一代。

use super::batch::{Committed, Receipt, SaveBatch};
use crate::codec::encode_chunk;
use crate::error::SaveError;
use crate::generation::{GenStore, Manifest, SaveIo};
use crate::region::{self, Entries, RegionPos};
use mw_world::BlockId;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, RwLock};
use std::thread::{self, JoinHandle};

/// 最新已提交一代的清单快照，读侧据此找文件。提交成功后、回执发出之前更新。
pub(super) type Snapshot = Arc<RwLock<Option<Arc<Manifest>>>>;

/// 写盘线程句柄。有界通道容量 1：一个在途、一个排队，满了由调用方合并重发。
pub struct SaveWriter<Io: SaveIo + Send + 'static> {
    tx: Option<SyncSender<SaveBatch>>,
    rx: Mutex<Receiver<Receipt>>,
    thread: Option<JoinHandle<GenStore<Io>>>,
    snapshot: Snapshot,
}

impl<Io: SaveIo + Send + 'static> SaveWriter<Io> {
    /// 启动写盘线程，不设解除钉住标志；等价于 [`SaveWriter::spawn_with_unpin`] 传入未置位的标志。
    pub fn spawn(store: GenStore<Io>) -> Self {
        Self::spawn_with_unpin(store, Arc::new(AtomicBool::new(false)))
    }

    /// 同 [`SaveWriter::spawn`]。`unpin` 被置位后，写盘线程在下一次提交前解除钉住并回收旧文件。
    pub fn spawn_with_unpin(store: GenStore<Io>, unpin: Arc<AtomicBool>) -> Self {
        let snapshot: Snapshot = Arc::new(RwLock::new(store.manifest().cloned().map(Arc::new)));
        let (tx, brx) = mpsc::sync_channel::<SaveBatch>(1);
        let (rtx, rx) = mpsc::channel();
        let snap = Arc::clone(&snapshot);
        let thread = thread::Builder::new()
            .name("mw-save-writer".into())
            .spawn(move || {
                let mut store = store;
                for batch in brx {
                    if unpin.swap(false, Ordering::SeqCst) {
                        store.unpin();
                        let _ = store.cleanup_orphans();
                    }
                    let id = batch.id;
                    let result = commit(&mut store, &batch).map_err(|e| e.to_string());
                    if result.is_ok() {
                        let m = store.manifest().cloned().map(Arc::new);
                        *snap.write().unwrap_or_else(|e| e.into_inner()) = m;
                    }
                    if rtx.send(Receipt { batch: id, result }).is_err() {
                        break;
                    }
                }
                store
            })
            .expect("启动写盘线程");
        Self {
            tx: Some(tx),
            rx: Mutex::new(rx),
            thread: Some(thread),
            snapshot,
        }
    }

    pub(super) fn snapshot(&self) -> Snapshot {
        Arc::clone(&self.snapshot)
    }

    /// 非阻塞交接。通道满（或线程已退出）时把批次还给调用方。
    pub fn try_submit(&self, b: SaveBatch) -> Result<(), Box<SaveBatch>> {
        match self.tx.as_ref().map(|t| t.try_send(b)) {
            Some(Ok(())) => Ok(()),
            Some(Err(TrySendError::Full(b) | TrySendError::Disconnected(b))) => Err(Box::new(b)),
            None => unreachable!("通道只在 finish 时拿走"),
        }
    }

    /// 阻塞交接（`barrier` 用）。线程已退出时把批次还给调用方。
    pub fn submit_blocking(&self, b: SaveBatch) -> Result<(), Box<SaveBatch>> {
        self.tx
            .as_ref()
            .expect("通道只在 finish 时拿走")
            .send(b)
            .map_err(|e| Box::new(e.0))
    }

    /// 取一个已到的回执，没有返回 `None`。
    pub fn try_receipt(&self) -> Option<Receipt> {
        self.rx
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .try_recv()
            .ok()
    }

    /// 阻塞等一个回执；线程已退出返回 `None`。
    pub fn recv_receipt(&self) -> Option<Receipt> {
        self.rx
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .recv()
            .ok()
    }

    /// 关闭通道、等线程把排队批次写完并退出，取回存储（测试与关闭用）。
    pub fn finish(mut self) -> GenStore<Io> {
        self.tx = None;
        self.thread
            .take()
            .expect("只 finish 一次")
            .join()
            .expect("写盘线程不应 panic")
    }
}

impl<Io: SaveIo + Send + 'static> Drop for SaveWriter<Io> {
    fn drop(&mut self) {
        self.tx = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn commit<Io: SaveIo>(store: &mut GenStore<Io>, b: &SaveBatch) -> Result<Committed, SaveError> {
    let table = &b.to_saved;
    let to_saved = |id: BlockId| table.get(id.0 as usize).copied().unwrap_or(id);
    let mut by_region: BTreeMap<RegionPos, Vec<usize>> = BTreeMap::new();
    for (i, (pos, _, _)) in b.chunks.iter().enumerate() {
        by_region
            .entry(region::region_of(*pos))
            .or_default()
            .push(i);
    }
    let mut bases = Vec::new();
    let mut deltas = Vec::new();
    for (r, idx) in by_region {
        let mut patch = Entries::new();
        for i in idx {
            let (pos, _, chunk) = &b.chunks[i];
            patch.insert(*pos, encode_chunk(chunk, &to_saved));
        }
        if let Some(info) = store.region_delta_info(r) {
            let delta_bytes = crate::region_v2::encode_delta(&patch);
            if crate::region_v2::should_use_delta(
                info.base_len,
                info.delta_count,
                info.delta_bytes,
                delta_bytes.len(),
            ) {
                deltas.push((r, delta_bytes));
                continue;
            }
        }
        let mut entries: Entries = store.read_region_entries(r)?.unwrap_or_default();
        entries.extend(patch);
        bases.push((r, region::encode_v2(&entries)));
    }
    let mut tx = store.begin_commit();
    if let Some((_, m)) = &b.meta {
        tx.set_meta(m.to_vec());
    }
    for (r, bytes) in bases {
        tx.put_region(r, bytes);
    }
    for (r, bytes) in deltas {
        tx.put_region_delta(r, bytes);
    }
    for (d, _) in &b.removed {
        tx.remove_domain(d);
    }
    for (d, _, bytes) in &b.domains {
        tx.put_domain(d, bytes.to_vec());
    }
    for d in &b.dims.declared {
        tx.declare_dim(d);
    }
    for (d, r, _, bytes) in &b.dims.regions {
        tx.put_region_in(d, *r, bytes.to_vec());
    }
    for (d, n, _) in &b.dims.removed {
        tx.remove_domain_in(d, n);
    }
    for (d, n, _, bytes) in &b.dims.domains {
        tx.put_domain_in(d, n, bytes.to_vec());
    }
    let generation = tx.commit(b.time_ms)?;
    Ok(Committed {
        batch: b.id,
        generation,
        meta: b.meta.as_ref().map(|m| m.0),
        chunks: b.chunks.iter().map(|c| (c.0, c.1)).collect(),
        domains: b.domains.iter().map(|d| (d.0.clone(), d.1)).collect(),
        removed: b.removed.clone(),
        dims: b.dims.ack(),
    })
}
