//! 非主维度随一代提交：编码脏区域、并进同一次事务、后台模式交接给写盘线程。

use crate::generation::{CommitTx, DirIo, Pos3};
use crate::gens::Batch;
use crate::region;
use crate::store::DirStore;
use std::sync::Arc;

/// 本次提交里非主维度的区域文件与声明。
pub(crate) struct DimParts {
    regions: Vec<(String, Pos3, Vec<u8>)>,
    declared: Vec<String>,
}

impl DirStore {
    /// 编码全部脏区域并取出待声明的维度；成功提交后调用 [`Self::dim_flushed`]。
    pub(crate) fn dim_parts(&self) -> DimParts {
        let mut regions = Vec::new();
        for (d, x) in &self.dimx.data {
            for r in &x.dirty {
                if let Some(e) = x.regions.get(r) {
                    regions.push((d.clone(), *r, region::encode_v2(e)));
                }
            }
        }
        DimParts {
            regions,
            declared: self.dimx.declared.iter().cloned().collect(),
        }
    }

    /// 本批的区域、声明与批次里的状态域并进一次提交。
    pub(crate) fn dim_apply(tx: &mut CommitTx<'_, DirIo>, parts: &DimParts, batch: Option<&Batch>) {
        for d in &parts.declared {
            tx.declare_dim(d);
        }
        for (d, r, b) in &parts.regions {
            tx.put_region_in(d, *r, b.clone());
        }
        if let Some(b) = batch {
            for (d, n) in &b.dim_removed {
                tx.remove_domain_in(d, n);
            }
            for ((d, n), bytes) in &b.dim_domains {
                tx.put_domain_in(d, n, bytes.clone());
            }
        }
    }

    /// 提交成功（或已交给写盘线程）后清脏标记与声明；非后台模式丢掉超出上限的干净区域。
    pub(crate) fn dim_flushed(&mut self) {
        self.dimx.declared.clear();
        let keep = self.bg.is_some();
        for x in self.dimx.data.values_mut() {
            x.dirty.clear();
            if !keep && x.regions.len() > crate::store::MAX_CACHED_REGIONS {
                x.regions.clear();
            }
        }
    }

    /// 后台模式：把脏区域、声明与批次里的状态域交给写盘线程暂存。
    pub(crate) fn dim_stage_bg(&mut self, batch: Option<&mut Batch>) {
        let parts = self.dim_parts();
        let Some(bg) = self.bg.as_mut() else { return };
        for d in &parts.declared {
            bg.saver.stage_dim_declare(d);
        }
        for (d, r, b) in parts.regions {
            bg.saver.stage_dim_region(&d, r, Arc::from(b));
        }
        if let Some(b) = batch {
            for (d, n) in std::mem::take(&mut b.dim_removed) {
                bg.saver.stage_dim_remove(&d, &n);
            }
            for ((d, n), bytes) in std::mem::take(&mut b.dim_domains) {
                bg.saver.stage_dim_domain(&d, &n, Arc::from(bytes));
            }
        }
        self.dim_flushed();
    }

    /// 是否有未提交的非主维度脏区域或声明。
    pub(crate) fn dim_dirty(&self) -> bool {
        !self.dimx.declared.is_empty() || self.dimx.data.values().any(|x| !x.dirty.is_empty())
    }
}
