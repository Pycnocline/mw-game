//! 代文件存储的区域增量补丁链读取与压紧信息查询。

use super::io::SaveIo;
use super::manifest::FileRef;
use super::names::{is_main, Pos3, MAIN_DIM};
use super::store::GenStore;
use crate::error::SaveError;
use crate::region::{self, Entries};

/// 某区域当前基础文件与增量补丁链的统计信息（用于压紧判定，不读文件内容）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegionDeltaInfo {
    /// 基础区域文件字节数。
    pub base_len: u64,
    /// 当前挂接的增量补丁个数。
    pub delta_count: usize,
    /// 全部增量补丁字节数总和。
    pub delta_bytes: u64,
}

fn verify_file(io: &dyn SaveIo, f: &FileRef) -> Result<Vec<u8>, SaveError> {
    let bad = |what: &str| SaveError::Corrupt(format!("{}：{what}", f.name));
    if io.len(&f.name)? != Some(f.len) {
        return Err(bad("缺失或字节数不符"));
    }
    let bytes = io.read(&f.name)?;
    if !f.matches_sum(&bytes) {
        return Err(bad("校验不符"));
    }
    Ok(bytes)
}

impl<Io: SaveIo> GenStore<Io> {
    /// 查询主维度某区域的增量补丁链统计；没有基础区域返回 `None`。
    pub fn region_delta_info(&self, pos: Pos3) -> Option<RegionDeltaInfo> {
        self.region_delta_info_in(MAIN_DIM, pos)
    }

    /// 查询指定维度某区域的增量补丁链统计；没有基础区域返回 `None`。
    pub fn region_delta_info_in(&self, dim: &str, pos: Pos3) -> Option<RegionDeltaInfo> {
        let m = self.cur.as_ref()?;
        let (base, deltas) = if is_main(dim) {
            (m.regions.get(&pos)?, m.region_deltas.get(&pos))
        } else {
            let key = (dim.to_string(), pos);
            (m.dim_regions.get(&key)?, m.dim_region_deltas.get(&key))
        };
        let (delta_count, delta_bytes) =
            deltas.map_or((0, 0), |v| (v.len(), v.iter().map(|f| f.len).sum::<u64>()));
        Some(RegionDeltaInfo {
            base_len: base.len,
            delta_count,
            delta_bytes,
        })
    }

    /// 读取并合并主维度某区域的基础文件与全部增量补丁（校验每个文件与每条区块）。
    pub fn read_region_entries(&self, pos: Pos3) -> Result<Option<Entries>, SaveError> {
        self.read_region_entries_in(MAIN_DIM, pos)
    }

    /// 读取并合并指定维度某区域的基础文件与全部增量补丁（校验每个文件与每条区块）。
    pub fn read_region_entries_in(
        &self,
        dim: &str,
        pos: Pos3,
    ) -> Result<Option<Entries>, SaveError> {
        let Some(m) = self.cur.as_ref() else {
            return Ok(None);
        };
        let (base_ref, delta_refs) = if is_main(dim) {
            (m.regions.get(&pos), m.region_deltas.get(&pos))
        } else {
            let key = (dim.to_string(), pos);
            (m.dim_regions.get(&key), m.dim_region_deltas.get(&key))
        };
        let Some(base_ref) = base_ref else {
            return Ok(None);
        };
        let base_bytes = verify_file(&self.io, base_ref)?;
        let mut delta_bufs = Vec::new();
        if let Some(deltas) = delta_refs {
            delta_bufs.reserve(deltas.len());
            for f in deltas {
                delta_bufs.push(verify_file(&self.io, f)?);
            }
        }
        let refs: Vec<&[u8]> = delta_bufs.iter().map(Vec::as_slice).collect();
        region::decode_chain(Some(&base_bytes), &refs).map(Some)
    }
}
