//! 第 N 代清单：规范文本格式，末行校验和覆盖其余全部字节。
//!
//! - 版本 2 / 3（旧格式，只读兼容）：32 位 FNV-1a 校验和（8 位十六进制）。
//! - 版本 4（新格式，默认写入）：`algo fast64` 64 位分块快速校验和（16 位十六进制），
//!   并支持 `region_delta` 区域增量补丁链。

use super::names::Pos3;
use crate::checksum::ChecksumAlgo;
use crate::error::SaveError;
use std::collections::{BTreeMap, BTreeSet};

pub(super) const MAGIC: &str = "mw-save-manifest";
/// 本程序能读的最高清单版本。更高的版本必须拒绝打开，而不是当作损坏退回上一代。
pub const MAX_VERSION: u32 = 4;

/// 清单里对一个文件的引用。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileRef {
    /// 目录内文件名。
    pub name: String,
    /// 字节数。
    pub len: u64,
    /// 内容校验和（FNV-1a-32 零扩展至 `u64`，或 Fast64 完整 64 位值）。
    pub sum: u64,
    /// 本文件引用采用的校验和算法。
    pub algo: ChecksumAlgo,
}

impl FileRef {
    /// 以新格式默认算法（`Fast64`）生成文件引用。
    pub(crate) fn of(name: String, bytes: &[u8]) -> Self {
        Self::of_with(name, bytes, ChecksumAlgo::Fast64)
    }

    /// 以指定算法生成文件引用。
    pub(crate) fn of_with(name: String, bytes: &[u8], algo: ChecksumAlgo) -> Self {
        Self {
            name,
            len: bytes.len() as u64,
            sum: algo.compute(bytes),
            algo,
        }
    }

    /// 校验给定字节是否与本文件引用的长度和校验和一致。
    pub fn matches(&self, bytes: &[u8]) -> bool {
        bytes.len() as u64 == self.len && self.algo.compute(bytes) == self.sum
    }

    /// 仅校验内容校验和是否一致。
    pub fn matches_sum(&self, bytes: &[u8]) -> bool {
        self.algo.compute(bytes) == self.sum
    }

    /// 格式化为清单里的定长十六进制校验和字符串。
    pub fn sum_hex(&self) -> String {
        self.algo.format_hex(self.sum)
    }
}

/// 一代存档的完整文件清单。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    /// 代号。
    pub gen: u64,
    /// 上一代代号。
    pub prev: Option<u64>,
    /// 写出时的游戏时间，仅展示。
    pub time_ms: u64,
    /// 本清单正文与新文件使用的校验和算法。
    pub algo: ChecksumAlgo,
    /// 世界元数据文件。
    pub meta: FileRef,
    /// 基础区域文件，按坐标升序。
    pub regions: BTreeMap<Pos3, FileRef>,
    /// 主维度区域增量补丁链，按（坐标）索引、按生成代号升序排列。
    pub region_deltas: BTreeMap<Pos3, Vec<FileRef>>,
    /// 状态域文件，按域名升序。
    pub domains: BTreeMap<String, FileRef>,
    /// 声明过的非主维度（`FileSlug`）。只有主维度时为空。
    pub dims: BTreeSet<String>,
    /// 非主维度的基础区域文件，按（维度，坐标）升序。
    pub dim_regions: BTreeMap<(String, Pos3), FileRef>,
    /// 非主维度的区域增量补丁链，按（维度，坐标）索引、按生成代号升序排列。
    pub dim_region_deltas: BTreeMap<(String, Pos3), Vec<FileRef>>,
    /// 非主维度的状态域文件，按（维度，域名）升序。
    pub dim_domains: BTreeMap<(String, String), FileRef>,
}

pub(super) fn bad(what: &str) -> SaveError {
    SaveError::Corrupt(format!("清单：{what}"))
}

impl Manifest {
    /// 写成规范文本（默认新格式 v4：`algo fast64` 与 16 位十六进制校验和）。
    pub fn to_text(&self) -> String {
        if self.algo == ChecksumAlgo::Fnv1a32
            && self.region_deltas.is_empty()
            && self.dim_region_deltas.is_empty()
        {
            return self.to_legacy_text();
        }
        self.to_v4_text()
    }

    /// 写成旧格式版本 2/3 规范文本（FNV-1a-32，供旧格式兼容性测试使用）。
    pub fn to_legacy_text(&self) -> String {
        let version = if self.dims.is_empty() { 2 } else { 3 };
        let mut s = format!("{MAGIC} {version}\ngen {}\n", self.gen);
        match self.prev {
            Some(p) => s.push_str(&format!("prev {p}\n")),
            None => s.push_str("prev none\n"),
        }
        s.push_str(&format!("time_ms {}\n", self.time_ms));
        for d in &self.dims {
            s.push_str(&format!("dim {d}\n"));
        }
        let m = &self.meta;
        s.push_str(&format!(
            "meta {} {} {}\n",
            m.name,
            m.len,
            ChecksumAlgo::Fnv1a32.format_hex(m.sum)
        ));
        for (r, f) in &self.regions {
            s.push_str(&format!(
                "region {} {} {} {} {} {}\n",
                r[0],
                r[1],
                r[2],
                f.name,
                f.len,
                ChecksumAlgo::Fnv1a32.format_hex(f.sum)
            ));
        }
        for ((d, r), f) in &self.dim_regions {
            s.push_str(&format!(
                "region {d} {} {} {} {} {} {}\n",
                r[0],
                r[1],
                r[2],
                f.name,
                f.len,
                ChecksumAlgo::Fnv1a32.format_hex(f.sum)
            ));
        }
        for (d, f) in &self.domains {
            s.push_str(&format!(
                "domain {d} {} {} {}\n",
                f.name,
                f.len,
                ChecksumAlgo::Fnv1a32.format_hex(f.sum)
            ));
        }
        for ((dim, d), f) in &self.dim_domains {
            s.push_str(&format!(
                "domain {dim} {d} {} {} {}\n",
                f.name,
                f.len,
                ChecksumAlgo::Fnv1a32.format_hex(f.sum)
            ));
        }
        let sum = ChecksumAlgo::Fnv1a32.compute(s.as_bytes());
        s.push_str(&format!(
            "checksum {}\n",
            ChecksumAlgo::Fnv1a32.format_hex(sum)
        ));
        s
    }

    /// 写成版本 4 规范文本（`algo fast64`，支持 `region_delta` 补丁链）。
    pub fn to_v4_text(&self) -> String {
        let mut s = format!("{MAGIC} 4\ngen {}\n", self.gen);
        match self.prev {
            Some(p) => s.push_str(&format!("prev {p}\n")),
            None => s.push_str("prev none\n"),
        }
        s.push_str(&format!("time_ms {}\n", self.time_ms));
        s.push_str(&format!("algo {}\n", ChecksumAlgo::Fast64.as_str()));
        for d in &self.dims {
            s.push_str(&format!("dim {d}\n"));
        }
        let m = &self.meta;
        s.push_str(&format!("meta {} {} {}\n", m.name, m.len, m.sum_hex()));
        for (r, f) in &self.regions {
            s.push_str(&format!(
                "region {} {} {} {} {} {}\n",
                r[0],
                r[1],
                r[2],
                f.name,
                f.len,
                f.sum_hex()
            ));
        }
        for (r, deltas) in &self.region_deltas {
            for f in deltas {
                s.push_str(&format!(
                    "region_delta {} {} {} {} {} {}\n",
                    r[0],
                    r[1],
                    r[2],
                    f.name,
                    f.len,
                    f.sum_hex()
                ));
            }
        }
        for ((d, r), f) in &self.dim_regions {
            s.push_str(&format!(
                "region {d} {} {} {} {} {} {}\n",
                r[0],
                r[1],
                r[2],
                f.name,
                f.len,
                f.sum_hex()
            ));
        }
        for ((d, r), deltas) in &self.dim_region_deltas {
            for f in deltas {
                s.push_str(&format!(
                    "region_delta {d} {} {} {} {} {} {}\n",
                    r[0],
                    r[1],
                    r[2],
                    f.name,
                    f.len,
                    f.sum_hex()
                ));
            }
        }
        for (d, f) in &self.domains {
            s.push_str(&format!(
                "domain {d} {} {} {}\n",
                f.name,
                f.len,
                f.sum_hex()
            ));
        }
        for ((dim, d), f) in &self.dim_domains {
            s.push_str(&format!(
                "domain {dim} {d} {} {} {}\n",
                f.name,
                f.len,
                f.sum_hex()
            ));
        }
        let sum = ChecksumAlgo::Fast64.compute(s.as_bytes());
        s.push_str(&format!(
            "checksum {}\n",
            ChecksumAlgo::Fast64.format_hex(sum)
        ));
        s
    }

    /// 本清单引用的全部文件名（含全部区域增量补丁）。
    pub fn files(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.meta.name.as_str())
            .chain(self.regions.values().map(|f| f.name.as_str()))
            .chain(
                self.region_deltas
                    .values()
                    .flat_map(|v| v.iter().map(|f| f.name.as_str())),
            )
            .chain(self.domains.values().map(|f| f.name.as_str()))
            .chain(self.dim_regions.values().map(|f| f.name.as_str()))
            .chain(
                self.dim_region_deltas
                    .values()
                    .flat_map(|v| v.iter().map(|f| f.name.as_str())),
            )
            .chain(self.dim_domains.values().map(|f| f.name.as_str()))
    }
}
