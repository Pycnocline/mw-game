//! `DirStore` 的后台写盘模式：改动交给写盘线程提交，调用线程不做编码和 fsync。
//!
//! 开启后，区块写入先进带序号的待提交表，`flush` 只暂存元数据与域并非阻塞交接；
//! 读取先查待提交表，再读最新已提交一代。需要落盘保证的场合（退出、手动存档）调用
//! [`DirStore::barrier`]。进入后台模式后不再用本存储里的旧视图做任何写操作。

use crate::background::{RegionReader, Saver};
use crate::error::SaveError;
use crate::generation::{DirIo, FileRef};
use crate::store::DirStore;
use mw_coord::Coord;
use mw_world::{BlockId, Chunk, ChunkPos};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

pub(crate) struct Bg {
    pub(crate) saver: Saver<DirIo>,
    pub(crate) unpin: Arc<AtomicBool>,
    to_saved: Arc<[BlockId]>,
    pub(crate) reader: RegionReader,
}

impl Drop for Bg {
    fn drop(&mut self) {
        let _ = self.saver.barrier(&self.to_saved, 0);
    }
}

impl DirStore {
    /// 开启后台写盘。须是可写的代文件布局；调用方持有存档锁。已开启时什么也不做。
    ///
    /// 开启后 [`DirStore::fork_terrain`] 与 `read_saved_cells` 只看最近已提交的一代，
    /// 调用前先 [`DirStore::barrier`]。
    pub fn enable_background(&mut self) -> Result<(), SaveError> {
        self.ensure_writable()?;
        if self.bg.is_some() {
            return Ok(());
        }
        let g = self
            .gens
            .as_ref()
            .ok_or_else(|| SaveError::Corrupt("旧布局不支持后台写盘".into()))?;
        let mut store = g.store.view_clone(DirIo::new(&self.dir)?);
        if g.patrol.is_some() {
            store.pin_open();
        }
        let unpin = Arc::new(AtomicBool::new(false));
        let saver = Saver::with_unpin(store, Arc::clone(&unpin));
        let reader = saver.reader(Box::new(DirIo::open_readonly(&self.dir)?));
        self.bg = Some(Box::new(Bg {
            saver,
            unpin,
            to_saved: Arc::from(self.to_saved.clone()),
            reader,
        }));
        Ok(())
    }

    /// 是否处于后台写盘模式。
    pub fn is_background(&self) -> bool {
        self.bg.is_some()
    }

    fn bg_ref(&mut self) -> &mut Bg {
        self.bg.as_mut().expect("后台写盘模式")
    }

    /// 非阻塞交接全部已暂存内容。上一次提交失败时返回错误（内容仍保留，下次自动重试）。
    pub fn kick(&mut self) -> Result<(), SaveError> {
        let bg = self.bg_ref();
        let to_saved = Arc::clone(&bg.to_saved);
        bg.saver.kick(&to_saved, 0);
        bg.saver.poll();
        match bg.saver.last_error() {
            Some(e) => Err(SaveError::Corrupt(e.to_string())),
            None => Ok(()),
        }
    }

    /// 阻塞到全部已暂存内容落盘（退出、返回标题、手动存档）。非后台模式先 `flush`。
    pub fn barrier(&mut self) -> Result<(), SaveError> {
        if self.bg.is_none() {
            return crate::store::ChunkStore::flush(self);
        }
        self.bg_stage()?;
        let bg = self.bg_ref();
        let to_saved = Arc::clone(&bg.to_saved);
        bg.saver.barrier(&to_saved, 0)
    }

    /// 后台模式的 `flush`：暂存元数据与批次里的域，交接给写盘线程。
    pub(crate) fn bg_flush(&mut self) -> Result<(), SaveError> {
        self.bg_stage()?;
        self.kick()
    }

    fn bg_stage(&mut self) -> Result<(), SaveError> {
        self.ensure_writable()?;
        let text = self.meta().to_text();
        let changed = self.meta_disk.as_deref() != Some(text.as_str());
        let mut batch = self.gens.as_mut().and_then(|g| g.batch.take());
        self.dim_stage_bg(batch.as_mut());
        let bg = self.bg_ref();
        // 名称表可能新增方块名，元数据随每次交接一起提交，保证区域不会先于它落盘。
        if changed || batch.is_some() {
            bg.saver.stage_meta(Arc::from(text.as_bytes()));
        }
        if let Some(b) = batch {
            b.removed
                .iter()
                .for_each(|d| bg.saver.stage_remove_domain(d));
            for (d, bytes) in b.domains {
                bg.saver.stage_domain(&d, Arc::from(bytes));
            }
        }
        self.meta_disk = Some(text);
        Ok(())
    }

    pub(crate) fn bg_put(&mut self, pos: ChunkPos, chunk: &Chunk) {
        self.bg_ref()
            .saver
            .stage_chunk(pos, Arc::new(chunk.clone()));
    }

    pub(crate) fn bg_get(&self, pos: ChunkPos) -> Result<Option<Chunk>, SaveError> {
        let bg = self.bg.as_ref().expect("后台写盘模式");
        bg.reader.read_chunk(pos, &self.remap)
    }

    /// 批次之外直接写域：暂存并非阻塞交接。
    pub(crate) fn bg_write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.bg_ref().saver.stage_domain(domain, Arc::from(bytes));
        self.kick()
    }

    pub(crate) fn bg_remove_state(&mut self, domain: &str) -> Result<(), SaveError> {
        self.bg_ref().saver.stage_remove_domain(domain);
        self.kick()
    }

    /// 元数据改动：批次外立即暂存交接，批次内由 `flush` 统一处理。
    pub(crate) fn bg_meta_changed(&mut self) -> Result<(), SaveError> {
        if self.gens.as_ref().is_some_and(|g| g.batch.is_some()) {
            if let Some(b) = self.gens.as_mut().and_then(|g| g.batch.as_mut()) {
                b.meta = true;
            }
            return Ok(());
        }
        self.bg_flush()
    }

    pub(crate) fn bg_direct(&self) -> bool {
        self.bg.is_some() && self.gens.as_ref().is_none_or(|g| g.batch.is_none())
    }

    /// 先看暂存（含待删除），再读最新已提交一代。
    pub(crate) fn bg_read_state(&self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        if let Some(b) = self
            .gens
            .as_ref()
            .and_then(|g| g.batch.as_ref())
            .and_then(|b| b.domains.get(domain))
        {
            return Ok(Some(b.clone()));
        }
        let bg = self.bg.as_ref().expect("后台写盘模式");
        match bg.saver.staged_domain(domain) {
            Some(staged) => Ok(staged.map(|b| b.to_vec())),
            None => bg.reader.domain_bytes(domain),
        }
    }

    pub(crate) fn bg_region_entries(
        &self,
        r: [Coord; 3],
    ) -> Result<Option<crate::region::Entries>, SaveError> {
        self.bg
            .as_ref()
            .expect("后台写盘模式")
            .reader
            .region_entries(r)
    }

    /// 最近已提交一代的代号。
    pub(crate) fn bg_generation(&self) -> Option<u64> {
        self.bg.as_ref()?.saver.latest_manifest().map(|m| m.gen)
    }

    pub(crate) fn bg_domain_file(&self, domain: &str) -> Option<FileRef> {
        let m = self.bg.as_ref()?.saver.latest_manifest()?;
        m.domains.get(domain).cloned()
    }
}
