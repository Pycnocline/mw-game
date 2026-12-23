//! 读侧：先查待提交表，再读最新已提交一代，不被写盘线程挡住。

use super::pending::Pending;
use super::writer::Snapshot;
use crate::codec::decode_chunk;
use crate::error::SaveError;
use crate::generation::{FileRef, SaveIo};
use crate::region::{self, Entries};
use mw_coord::Coord;
use mw_world::{Chunk, ChunkPos, ChunkSource, IdRemap};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

const CACHE_REGIONS: usize = 16;

/// 区域读取器。按次短读、不持有文件句柄（部分平台持句柄会让删旧文件失败）。
/// 区域基础与增量补丁文件名带代号且不可变，所以按链签名缓存解码结果是安全的。
pub struct RegionReader {
    pending: Pending,
    snap: Snapshot,
    io: Box<dyn SaveIo + Send + Sync>,
    cache: Mutex<BTreeMap<String, Arc<Entries>>>,
}

fn chain_key(base: &FileRef, deltas: &[FileRef]) -> String {
    let mut key = base.name.clone();
    for d in deltas {
        key.push('+');
        key.push_str(&d.name);
    }
    key
}

impl RegionReader {
    pub(super) fn new(pending: Pending, snap: Snapshot, io: Box<dyn SaveIo + Send + Sync>) -> Self {
        Self {
            pending,
            snap,
            io,
            cache: Mutex::new(BTreeMap::new()),
        }
    }

    fn entries(&self, r: [Coord; 3]) -> Result<Option<Arc<Entries>>, SaveError> {
        // 读到一半快照换代、旧文件被回收时重试一次。
        let mut last = None;
        for _ in 0..2 {
            let m = self.snap.read().unwrap_or_else(|e| e.into_inner()).clone();
            let Some(base) = m.as_ref().and_then(|m| m.regions.get(&r)).cloned() else {
                return Ok(None);
            };
            let deltas: Vec<FileRef> = m
                .as_ref()
                .and_then(|m| m.region_deltas.get(&r))
                .cloned()
                .unwrap_or_default();
            let key = chain_key(&base, &deltas);
            if let Some(e) = self
                .cache
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get(&key)
            {
                return Ok(Some(Arc::clone(e)));
            }
            let read_one = |f: &FileRef| -> Result<Vec<u8>, SaveError> {
                let b = self.io.read(&f.name)?;
                if f.matches(&b) {
                    Ok(b)
                } else {
                    Err(SaveError::Corrupt(format!("{}：校验不符", f.name)))
                }
            };
            match (|| -> Result<Entries, SaveError> {
                let base_bytes = read_one(&base)?;
                let mut delta_bufs = Vec::with_capacity(deltas.len());
                for d in &deltas {
                    delta_bufs.push(read_one(d)?);
                }
                let refs: Vec<&[u8]> = delta_bufs.iter().map(Vec::as_slice).collect();
                region::decode_chain(Some(&base_bytes), &refs)
            })() {
                Ok(decoded) => {
                    let e = Arc::new(decoded);
                    let mut c = self.cache.lock().unwrap_or_else(|e| e.into_inner());
                    if c.len() >= CACHE_REGIONS {
                        c.clear();
                    }
                    c.insert(key, Arc::clone(&e));
                    return Ok(Some(e));
                }
                Err(e) => last = Some(e),
            }
        }
        Err(last.expect("两次都失败"))
    }

    fn read_ref(&self, f: &FileRef) -> Result<Vec<u8>, SaveError> {
        let b = self.io.read(&f.name)?;
        if !f.matches(&b) {
            return Err(SaveError::Corrupt(format!("{}：校验不符", f.name)));
        }
        Ok(b)
    }

    fn manifest(&self) -> Option<Arc<crate::generation::Manifest>> {
        self.snap.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// 最新已提交一代里某区域的完整合并条目（基础文件 + 增量补丁链，已校验）。
    pub fn region_entries(&self, r: [Coord; 3]) -> Result<Option<Entries>, SaveError> {
        let Some(m) = self.manifest() else {
            return Ok(None);
        };
        let Some(base) = m.regions.get(&r).cloned() else {
            return Ok(None);
        };
        let base_bytes = self.read_ref(&base)?;
        let mut delta_bufs = Vec::new();
        if let Some(deltas) = m.region_deltas.get(&r) {
            for d in deltas {
                delta_bufs.push(self.read_ref(d)?);
            }
        }
        let refs: Vec<&[u8]> = delta_bufs.iter().map(Vec::as_slice).collect();
        region::decode_chain(Some(&base_bytes), &refs).map(Some)
    }

    /// 最新已提交一代里某区域基础文件的字节（已校验）。
    pub fn region_bytes(&self, r: [Coord; 3]) -> Result<Option<Vec<u8>>, SaveError> {
        let f = self.manifest().and_then(|m| m.regions.get(&r).cloned());
        f.map(|f| self.read_ref(&f)).transpose()
    }

    /// 最新已提交一代里某主维度状态域的字节（已校验）。
    pub fn domain_bytes(&self, name: &str) -> Result<Option<Vec<u8>>, SaveError> {
        let f = self.manifest().and_then(|m| m.domains.get(name).cloned());
        f.map(|f| self.read_ref(&f)).transpose()
    }

    /// 最新已提交一代里某非主维度区域的完整合并条目（基础文件 + 增量补丁链，已校验）。
    pub fn dim_region_entries(
        &self,
        dim: &str,
        r: [Coord; 3],
    ) -> Result<Option<Entries>, SaveError> {
        let Some(m) = self.manifest() else {
            return Ok(None);
        };
        let key = (dim.to_string(), r);
        let Some(base) = m.dim_regions.get(&key).cloned() else {
            return Ok(None);
        };
        let base_bytes = self.read_ref(&base)?;
        let mut delta_bufs = Vec::new();
        if let Some(deltas) = m.dim_region_deltas.get(&key) {
            for d in deltas {
                delta_bufs.push(self.read_ref(d)?);
            }
        }
        let refs: Vec<&[u8]> = delta_bufs.iter().map(Vec::as_slice).collect();
        region::decode_chain(Some(&base_bytes), &refs).map(Some)
    }

    /// 最新已提交一代里某非主维度区域基础文件的字节（已校验）。
    pub fn dim_region_bytes(&self, dim: &str, r: [Coord; 3]) -> Result<Option<Vec<u8>>, SaveError> {
        let f = self
            .manifest()
            .and_then(|m| m.dim_regions.get(&(dim.to_string(), r)).cloned());
        f.map(|f| self.read_ref(&f)).transpose()
    }

    /// 最新已提交一代里某非主维度状态域的字节（已校验）。
    pub fn dim_domain_bytes(&self, dim: &str, name: &str) -> Result<Option<Vec<u8>>, SaveError> {
        let key = (dim.to_string(), name.to_string());
        let f = self
            .manifest()
            .and_then(|m| m.dim_domains.get(&key).cloned());
        f.map(|f| self.read_ref(&f)).transpose()
    }

    /// 读一个区块：待提交表优先，其次最新已提交一代；都没有返回 `None`。
    pub fn read_chunk(&self, pos: ChunkPos, remap: &IdRemap) -> Result<Option<Chunk>, SaveError> {
        if let Some(c) = self.pending.get(pos) {
            return Ok(Some((*c).clone()));
        }
        let Some(entries) = self.entries(region::region_of(pos))? else {
            return Ok(None);
        };
        entries
            .get(&pos)
            .map(|b| decode_chunk(b, remap))
            .transpose()
    }
}

/// 读档优先的区块来源：改过的读存档（含未提交），其余交给生成器。读不出来时退回生成器。
pub struct BackgroundSource<S: ChunkSource> {
    generator: S,
    reader: RegionReader,
    remap: IdRemap,
}

impl<S: ChunkSource> BackgroundSource<S> {
    /// `generator` 为回退的生成器，`reader` 读存档，`remap` 把存档方块编号换成当前编号。
    pub fn new(generator: S, reader: RegionReader, remap: IdRemap) -> Self {
        Self {
            generator,
            reader,
            remap,
        }
    }
}

impl<S: ChunkSource> ChunkSource for BackgroundSource<S> {
    fn generate(&self, pos: ChunkPos) -> Chunk {
        match self.reader.read_chunk(pos, &self.remap) {
            Ok(Some(c)) => c,
            _ => self.generator.generate(pos),
        }
    }
}
