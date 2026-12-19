//! 第 N 代清单：规范文本格式，末行校验和覆盖其余全部字节。

use super::names::Pos3;
use crate::error::SaveError;
use crate::region::checksum;
use std::collections::{BTreeMap, BTreeSet};

pub(super) const MAGIC: &str = "mw-save-manifest";
/// 本程序能读的最高清单版本。更高的版本必须拒绝打开，而不是当作损坏退回上一代。
pub(super) const MAX_VERSION: u32 = 3;

/// 清单里对一个文件的引用。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileRef {
    /// 目录内文件名。
    pub name: String,
    /// 字节数。
    pub len: u64,
    /// 内容校验和。
    pub sum: u32,
}

impl FileRef {
    pub(crate) fn of(name: String, bytes: &[u8]) -> Self {
        Self {
            name,
            len: bytes.len() as u64,
            sum: checksum(bytes),
        }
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
    /// 世界元数据文件。
    pub meta: FileRef,
    /// 区域文件，按坐标升序。
    pub regions: BTreeMap<Pos3, FileRef>,
    /// 状态域文件，按域名升序。
    pub domains: BTreeMap<String, FileRef>,
    /// 声明过的非主维度（`FileSlug`）。只有主维度时为空，清单文本与单维度时逐字节相同。
    pub dims: BTreeSet<String>,
    /// 非主维度的区域文件，按（维度，坐标）升序。
    pub dim_regions: BTreeMap<(String, Pos3), FileRef>,
    /// 非主维度的状态域文件，按（维度，域名）升序。
    pub dim_domains: BTreeMap<(String, String), FileRef>,
}

pub(super) fn bad(what: &str) -> SaveError {
    SaveError::Corrupt(format!("清单：{what}"))
}

impl Manifest {
    /// 写成规范文本。
    pub fn to_text(&self) -> String {
        // 没有额外维度时仍是版本 2，和单维度存档逐字节相同；有额外维度写版本 3。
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
        s.push_str(&format!("meta {} {} {:08x}\n", m.name, m.len, m.sum));
        for (r, f) in &self.regions {
            s.push_str(&format!(
                "region {} {} {} {} {} {:08x}\n",
                r[0], r[1], r[2], f.name, f.len, f.sum
            ));
        }
        for ((d, r), f) in &self.dim_regions {
            s.push_str(&format!(
                "region {d} {} {} {} {} {} {:08x}\n",
                r[0], r[1], r[2], f.name, f.len, f.sum
            ));
        }
        for (d, f) in &self.domains {
            s.push_str(&format!("domain {d} {} {} {:08x}\n", f.name, f.len, f.sum));
        }
        for ((dim, d), f) in &self.dim_domains {
            s.push_str(&format!(
                "domain {dim} {d} {} {} {:08x}\n",
                f.name, f.len, f.sum
            ));
        }
        let sum = checksum(s.as_bytes());
        s.push_str(&format!("checksum {sum:08x}\n"));
        s
    }

    /// 本清单引用的全部文件名。
    pub fn files(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.meta.name.as_str())
            .chain(self.regions.values().map(|f| f.name.as_str()))
            .chain(self.domains.values().map(|f| f.name.as_str()))
            .chain(self.dim_regions.values().map(|f| f.name.as_str()))
            .chain(self.dim_domains.values().map(|f| f.name.as_str()))
    }
}
