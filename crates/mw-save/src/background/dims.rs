//! 非主维度内容的暂存与交接。区域按整文件字节暂存（主线程已编码），状态域按字节暂存，
//! 与主维度共用同一个批次、同一次提交，所以各维度与玩家状态在同一代落盘。

use super::saver::Saver;
use crate::generation::{Pos3, SaveIo};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// 交给写盘线程的非主维度内容，每项带暂存序号。
#[derive(Clone, Default)]
pub struct DimBatch {
    /// `(维度, 区域坐标, 序号, 整个区域文件)`。
    pub regions: Vec<(String, Pos3, u64, Arc<[u8]>)>,
    /// `(维度, 域名, 序号, 字节)`。
    pub domains: Vec<(String, String, u64, Arc<[u8]>)>,
    /// 显式删除的 `(维度, 域名, 序号)`。
    pub removed: Vec<(String, String, u64)>,
    /// 需要声明的维度（含没有文件的空维度）。
    pub declared: Vec<String>,
}

/// 提交回执里的对应项，调用方只清序号相符的暂存。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DimAck {
    /// 已落盘的区域文件 `(维度, 区域坐标, 序号)`。
    pub regions: Vec<(String, Pos3, u64)>,
    /// 已落盘的状态域 `(维度, 域名, 序号)`。
    pub domains: Vec<(String, String, u64)>,
    /// 已落盘的删除 `(维度, 域名, 序号)`。
    pub removed: Vec<(String, String, u64)>,
    /// 已声明的维度名。
    pub declared: Vec<String>,
}

impl DimBatch {
    pub(super) fn ack(&self) -> DimAck {
        DimAck {
            regions: self
                .regions
                .iter()
                .map(|(d, p, s, _)| (d.clone(), *p, *s))
                .collect(),
            domains: self
                .domains
                .iter()
                .map(|(d, n, s, _)| (d.clone(), n.clone(), *s))
                .collect(),
            removed: self.removed.clone(),
            declared: self.declared.clone(),
        }
    }
}

type Bytes = (u64, Arc<[u8]>);

/// 主线程侧的暂存表。
#[derive(Default)]
pub(super) struct DimStage {
    regions: BTreeMap<(String, Pos3), Bytes>,
    domains: BTreeMap<(String, String), Bytes>,
    removed: BTreeMap<(String, String), u64>,
    declared: BTreeSet<String>,
    seq: u64,
}

impl DimStage {
    pub(super) fn is_empty(&self) -> bool {
        self.regions.is_empty()
            && self.domains.is_empty()
            && self.removed.is_empty()
            && self.declared.is_empty()
    }

    pub(super) fn region(&mut self, dim: &str, pos: Pos3, bytes: Arc<[u8]>) {
        self.seq += 1;
        self.regions.insert((dim.into(), pos), (self.seq, bytes));
    }

    pub(super) fn domain(&mut self, dim: &str, name: &str, bytes: Arc<[u8]>) {
        self.seq += 1;
        let key = (dim.to_string(), name.to_string());
        self.removed.remove(&key);
        self.domains.insert(key, (self.seq, bytes));
    }

    pub(super) fn remove(&mut self, dim: &str, name: &str) {
        let key = (dim.to_string(), name.to_string());
        self.seq += 1;
        self.domains.remove(&key);
        self.removed.insert(key, self.seq);
    }

    pub(super) fn declare(&mut self, dim: &str) {
        self.declared.insert(dim.to_string());
    }

    pub(super) fn staged_domain(&self, dim: &str, name: &str) -> Option<Option<Arc<[u8]>>> {
        let key = (dim.to_string(), name.to_string());
        if self.removed.contains_key(&key) {
            return Some(None);
        }
        self.domains.get(&key).map(|(_, b)| Some(Arc::clone(b)))
    }

    pub(super) fn staged_region(&self, dim: &str, pos: Pos3) -> Option<Arc<[u8]>> {
        let key = (dim.to_string(), pos);
        self.regions.get(&key).map(|(_, b)| Arc::clone(b))
    }

    pub(super) fn build(&self) -> DimBatch {
        DimBatch {
            regions: self
                .regions
                .iter()
                .map(|((d, p), (s, b))| (d.clone(), *p, *s, Arc::clone(b)))
                .collect(),
            domains: self
                .domains
                .iter()
                .map(|((d, n), (s, b))| (d.clone(), n.clone(), *s, Arc::clone(b)))
                .collect(),
            removed: self
                .removed
                .iter()
                .map(|((d, n), s)| (d.clone(), n.clone(), *s))
                .collect(),
            declared: self.declared.iter().cloned().collect(),
        }
    }

    pub(super) fn ack(&mut self, a: &DimAck) {
        for (d, p, s) in &a.regions {
            let key = (d.clone(), *p);
            if self.regions.get(&key).is_some_and(|(cur, _)| cur == s) {
                self.regions.remove(&key);
            }
        }
        for (d, n, s) in &a.domains {
            let key = (d.clone(), n.clone());
            if self.domains.get(&key).is_some_and(|(cur, _)| cur == s) {
                self.domains.remove(&key);
            }
        }
        for (d, n, s) in &a.removed {
            let key = (d.clone(), n.clone());
            if self.removed.get(&key) == Some(s) {
                self.removed.remove(&key);
            }
        }
        for d in &a.declared {
            self.declared.remove(d);
        }
    }
}

impl<Io: SaveIo + Send + 'static> Saver<Io> {
    /// 暂存一个非主维度的整个区域文件（已编码）。
    pub fn stage_dim_region(&mut self, dim: &str, pos: Pos3, bytes: Arc<[u8]>) {
        self.dims.region(dim, pos, bytes);
    }

    /// 暂存一个非主维度的状态域。
    pub fn stage_dim_domain(&mut self, dim: &str, name: &str, bytes: Arc<[u8]>) {
        self.dims.domain(dim, name, bytes);
    }

    /// 暂存删除一个非主维度的状态域。
    pub fn stage_dim_remove(&mut self, dim: &str, name: &str) {
        self.dims.remove(dim, name);
    }

    /// 暂存声明一个非主维度（含没有文件的空维度）。
    pub fn stage_dim_declare(&mut self, dim: &str) {
        self.dims.declare(dim);
    }

    /// 暂存但尚未提交的非主维度状态域，语义同 [`Saver::staged_domain`]。
    pub fn staged_dim_domain(&self, dim: &str, name: &str) -> Option<Option<Arc<[u8]>>> {
        self.dims.staged_domain(dim, name)
    }

    /// 暂存但尚未提交的非主维度区域文件。
    pub fn staged_dim_region(&self, dim: &str, pos: Pos3) -> Option<Arc<[u8]>> {
        self.dims.staged_region(dim, pos)
    }
}
