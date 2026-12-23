//! 代文件布局的区域刷盘：优先写轻量 v2 增量补丁（`.mwd`），达到压紧阈值时写完整 v2 基础文件（`.mwr`）。

use crate::error::SaveError;
use crate::region::{self, RegionPos};
use crate::store::DirStore;

impl DirStore {
    /// 读代文件布局下一个区域的完整合并条目（基础文件 + 增量补丁链，已校验）。
    pub(crate) fn gen_region_entries(
        &self,
        r: RegionPos,
    ) -> Result<Option<region::Entries>, SaveError> {
        match &self.gens {
            Some(g) => g.store.read_region_entries(r),
            None => Ok(None),
        }
    }

    /// 把脏区域（优先写轻量 v2 增量补丁，达到压紧阈值时写完整 v2 基础文件）、缓冲的域和元数据合成一代提交。
    pub(crate) fn gen_flush(&mut self) -> Result<(), SaveError> {
        self.poll_patrol();
        let dirty: Vec<RegionPos> = self.dirty.iter().copied().collect();
        let mut bases = Vec::new();
        let mut deltas = Vec::new();
        for r in dirty {
            let delta_info = self
                .gens
                .as_ref()
                .and_then(|g| g.store.region_delta_info(r));
            let changed = self.dirty_chunks.get(&r).cloned();
            let entries = self.ensure_region(r)?;
            let mut wrote_delta = false;
            if let (Some(info), Some(ch)) = (delta_info, changed) {
                if !ch.is_empty() && ch.len() < entries.len() {
                    let mut patch = region::Entries::new();
                    for pos in ch {
                        if let Some(data) = entries.get(&pos) {
                            patch.insert(pos, data.clone());
                        }
                    }
                    let delta_bytes = crate::region_v2::encode_delta(&patch);
                    if crate::region_v2::should_use_delta(
                        info.base_len,
                        info.delta_count,
                        info.delta_bytes,
                        delta_bytes.len(),
                    ) {
                        deltas.push((r, delta_bytes));
                        wrote_delta = true;
                    }
                }
            }
            if !wrote_delta {
                bases.push((r, region::encode_v2(entries)));
            }
        }
        let meta_text = self.meta().to_text();
        let parts = self.dim_parts();
        let g = self.gens.as_mut().expect("代文件布局");
        let batch = g.batch.take();
        let mut tx = g.store.begin_commit();
        // 名称表可能在打开时追加了新方块名，元数据每次一起提交，保证引用它们的区域不会先于它落盘。
        tx.set_meta(meta_text.into_bytes());
        for (r, bytes) in bases {
            tx.put_region(r, bytes);
        }
        for (r, bytes) in deltas {
            tx.put_region_delta(r, bytes);
        }
        if let Some(b) = &batch {
            for d in &b.removed {
                tx.remove_domain(d);
            }
            for (d, bytes) in &b.domains {
                tx.put_domain(d, bytes.clone());
            }
        }
        Self::dim_apply(&mut tx, &parts, batch.as_ref());
        if let Err(e) = tx.commit(0) {
            g.batch = batch;
            return Err(e);
        }
        self.dirty.clear();
        self.dirty_chunks.clear();
        self.dim_flushed();
        Ok(())
    }
}
