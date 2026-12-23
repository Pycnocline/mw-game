//! 读侧：先查待提交表，再读最新已提交一代，不被写盘线程挡住。

use super::pending::Pending;
use super::writer::Snapshot;
use crate::codec::decode_chunk;
use crate::error::SaveError;
use crate::generation::SaveIo;
use crate::region::{self, checksum, Entries};
use mw_world::{Chunk, ChunkPos, ChunkSource, IdRemap};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

const CACHE_REGIONS: usize = 16;

/// 区域读取器。按次短读、不持有文件句柄（部分平台持句柄会让删旧文件失败）。
/// 区域文件名带代号且不可变，所以按文件名缓存解码结果是安全的。
pub struct RegionReader {
    pending: Pending,
    snap: Snapshot,
    io: Box<dyn SaveIo + Send + Sync>,
    cache: Mutex<BTreeMap<String, Arc<Entries>>>,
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

    fn entries(&self, r: [i32; 3]) -> Result<Option<Arc<Entries>>, SaveError> {
        // 读到一半快照换代、旧文件被回收时重试一次。
        let mut last = None;
        for _ in 0..2 {
            let m = self.snap.read().unwrap_or_else(|e| e.into_inner()).clone();
            let Some(f) = m.as_ref().and_then(|m| m.regions.get(&r)).cloned() else {
                return Ok(None);
            };
            if let Some(e) = self
                .cache
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get(&f.name)
            {
                return Ok(Some(Arc::clone(e)));
            }
            match self.io.read(&f.name) {
                Ok(b) if checksum(&b) == f.sum && b.len() as u64 == f.len => {
                    let e = Arc::new(region::decode(&b)?);
                    let mut c = self.cache.lock().unwrap_or_else(|e| e.into_inner());
                    if c.len() >= CACHE_REGIONS {
                        c.clear();
                    }
                    c.insert(f.name, Arc::clone(&e));
                    return Ok(Some(e));
                }
                Ok(_) => last = Some(SaveError::Corrupt(format!("{}：校验不符", f.name))),
                Err(e) => last = Some(e),
            }
        }
        Err(last.expect("两次都失败"))
    }

    fn read_ref(&self, f: &crate::generation::FileRef) -> Result<Vec<u8>, SaveError> {
        let b = self.io.read(&f.name)?;
        if b.len() as u64 != f.len || checksum(&b) != f.sum {
            return Err(SaveError::Corrupt(format!("{}：校验不符", f.name)));
        }
        Ok(b)
    }

    fn manifest(&self) -> Option<Arc<crate::generation::Manifest>> {
        self.snap.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// 最新已提交一代里某区域文件的字节（已校验）。
    pub fn region_bytes(&self, r: [i32; 3]) -> Result<Option<Vec<u8>>, SaveError> {
        let f = self.manifest().and_then(|m| m.regions.get(&r).cloned());
        f.map(|f| self.read_ref(&f)).transpose()
    }

    /// 最新已提交一代里某主维度状态域的字节（已校验）。
    pub fn domain_bytes(&self, name: &str) -> Result<Option<Vec<u8>>, SaveError> {
        let f = self.manifest().and_then(|m| m.domains.get(name).cloned());
        f.map(|f| self.read_ref(&f)).transpose()
    }

    /// 最新已提交一代里某非主维度区域文件的字节（已校验）。
    pub fn dim_region_bytes(&self, dim: &str, r: [i32; 3]) -> Result<Option<Vec<u8>>, SaveError> {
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
