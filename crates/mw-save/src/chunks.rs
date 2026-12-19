//! `DirStore` 的区块存取实现。

use crate::backup::write_atomic;
use crate::codec::{decode_chunk, encode_chunk};
use crate::error::SaveError;
use crate::region::{self, RegionPos};
use crate::store::{ChunkStore, DirStore, MAX_CACHED_REGIONS};
use mw_world::{BlockId, Chunk, ChunkPos};

impl ChunkStore for DirStore {
    fn get(&mut self, pos: ChunkPos) -> Result<Option<Chunk>, SaveError> {
        let remap = self.remap.clone();
        let entries = self.ensure_region(region::region_of(pos))?;
        match entries.get(&pos) {
            Some(bytes) => decode_chunk(bytes, &remap).map(Some).inspect_err(|e| {
                self.problems.push(format!("区块 {pos:?}：{e}"));
            }),
            None => Ok(None),
        }
    }

    fn put(&mut self, pos: ChunkPos, chunk: &Chunk) {
        let r = region::region_of(pos);
        let table = self.to_saved.clone();
        let to_saved = move |id: BlockId| table.get(id.0 as usize).copied().unwrap_or(id);
        let encoded = encode_chunk(chunk, &to_saved);
        match self.ensure_region(r) {
            Ok(entries) => {
                entries.insert(pos, encoded);
            }
            Err(_) => {
                self.staged.entry(r).or_default().insert(pos, encoded);
            }
        }
        self.dirty.insert(r);
    }

    fn flush(&mut self) -> Result<(), SaveError> {
        self.ensure_writable()?;
        if self.gens.is_some() {
            self.gen_flush()?;
            if self.regions.len() > MAX_CACHED_REGIONS {
                self.regions.retain(|r, _| self.dirty.contains(r));
            }
            return Ok(());
        }
        // 先写元数据，保证新注册方块名落盘后再写入引用它们的区域文件。
        // 元数据没变（例如刚由 update_meta 落盘）就不再重复 fsync。
        if self.meta_disk.as_deref() != Some(self.meta.to_text().as_str()) {
            self.persist_meta()?;
        }
        let dirty: Vec<RegionPos> = self.dirty.iter().copied().collect();
        for r in dirty {
            let bytes = {
                let entries = self.ensure_region(r)?;
                region::encode(entries)
            };
            write_atomic(&self.dir.join(region::file_name(r)), &bytes)?;
            self.dirty.remove(&r);
        }
        // 写完的区域都是干净的，超出上限就丢，之后需要时再读文件。
        if self.regions.len() > MAX_CACHED_REGIONS {
            self.regions.retain(|r, _| self.dirty.contains(r));
        }
        Ok(())
    }
}
