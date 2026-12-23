//! `DirStore` 的区块存取实现。

use crate::backup::write_atomic;
use crate::codec::{decode_chunk, encode_chunk};
use crate::error::SaveError;
use crate::region::{self, Entries, RegionPos};
use crate::store::{ChunkStore, DirStore, MAX_CACHED_REGIONS};
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos};
use std::borrow::Cow;

impl ChunkStore for DirStore {
    fn get(&mut self, pos: ChunkPos) -> Result<Option<Chunk>, SaveError> {
        if let Some(d) = self.dim_scope() {
            return self.dim_get(&d, pos);
        }
        if self.bg.is_some() {
            return self.bg_get(pos);
        }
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
        if let Some(d) = self.dim_scope() {
            return self.dim_put(&d, pos, chunk);
        }
        if self.bg.is_some() {
            return self.bg_put(pos, chunk);
        }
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
        self.dirty_chunks.entry(r).or_default().insert(pos);
    }

    fn flush(&mut self) -> Result<(), SaveError> {
        self.ensure_writable()?;
        if self.bg.is_some() {
            return self.bg_flush();
        }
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

impl DirStore {
    /// 只读查询。仅在文件不存在或区域中没有该区块时返回空，损坏文件原样保留。
    pub fn read_checked(&self, pos: ChunkPos) -> Result<Option<Chunk>, SaveError> {
        if let Some(d) = self.dim_scope() {
            let entries = self.dim_checked_region(&d, region::region_of(pos))?;
            return entries
                .and_then(|e| e.get(&pos).map(|b| decode_chunk(b, &self.remap)))
                .transpose();
        }
        if self.bg.is_some() {
            return self.bg_get(pos);
        }
        let Some(entries) = self.checked_region(region::region_of(pos))? else {
            return Ok(None);
        };
        entries
            .get(&pos)
            .map(|b| decode_chunk(b, &self.remap))
            .transpose()
    }

    /// 只读查询指定格子，保留输入顺序和重复坐标。缺少区域或区块时返回对应的
    /// `None`，已存的空气格返回 `Some(AIR)`。校验规则与 [`Self::read_checked`] 一致。
    /// 每个涉及的区域和区块最多解码一次，不生成地形，也不增加区域缓存。
    pub fn read_saved_cells(
        &self,
        positions: &[BlockPos],
    ) -> Result<Vec<Option<BlockId>>, SaveError> {
        let mut order: Vec<_> = positions
            .iter()
            .enumerate()
            .map(|(i, p)| (p.chunk(), i))
            .collect();
        order.sort_unstable_by_key(|&(c, _)| (region::region_of(c), c));
        let mut result = vec![None; positions.len()];
        for group in order.chunk_by(|a, b| region::region_of(a.0) == region::region_of(b.0)) {
            let Some(entries) = self.checked_region(region::region_of(group[0].0))? else {
                continue;
            };
            for cells in group.chunk_by(|a, b| a.0 == b.0) {
                let Some(bytes) = entries.get(&cells[0].0) else {
                    continue;
                };
                let chunk = decode_chunk(bytes, &self.remap)?;
                for &(_, i) in cells {
                    result[i] = Some(chunk.get(positions[i].local()));
                }
            }
        }
        Ok(result)
    }

    // 已缓存的区域可能含有本批未落盘的改动。冷读的区域只保留到本组查询结束。
    fn checked_region(&self, r: RegionPos) -> Result<Option<Cow<'_, Entries>>, SaveError> {
        if let Some(d) = self.dim_scope() {
            return self.dim_checked_region(&d, r);
        }
        if let Some(entries) = self.regions.get(&r) {
            return Ok(Some(Cow::Borrowed(entries)));
        }
        if self.bg.is_some() {
            return match self.bg_region_entries(r)? {
                Some(entries) => {
                    if entries.keys().any(|p| region::region_of(*p) != r) {
                        return Err(SaveError::Corrupt("区块与区域文件不符".into()));
                    }
                    Ok(Some(Cow::Owned(entries)))
                }
                None => Ok(None),
            };
        }
        if self.gens.is_some() {
            return match self.gen_region_entries(r)? {
                Some(entries) => {
                    if entries.keys().any(|p| region::region_of(*p) != r) {
                        return Err(SaveError::Corrupt("区块与区域文件不符".into()));
                    }
                    Ok(Some(Cow::Owned(entries)))
                }
                None => Ok(None),
            };
        }
        let read = std::fs::read(self.dir.join(region::file_name(r)))
            .map(Some)
            .map_err(SaveError::Io);
        let bytes = match read {
            Ok(Some(bytes)) => bytes,
            Ok(None) => return Ok(None),
            Err(SaveError::Io(e)) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        let entries = region::decode(&bytes)?;
        if entries.keys().any(|p| region::region_of(*p) != r) {
            return Err(SaveError::Corrupt("区块与区域文件不符".into()));
        }
        Ok(Some(Cow::Owned(entries)))
    }
}
