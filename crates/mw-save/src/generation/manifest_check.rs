//! 清单一致性校验：维度声明、文件归属、增量补丁链顺序与基础区域存在性、去重。

use super::manifest::{bad, FileRef, Manifest};
use super::names::{self, is_main, valid_domain, valid_slug, MAIN_DIM};
use crate::error::SaveError;
use std::collections::BTreeSet;

/// 文件名里的代号：最后一个 `.` 之前的数字段。
fn gen_in(name: &str, ext: &str) -> Option<u64> {
    name.strip_suffix(ext)?.rsplit_once('.')?.1.parse().ok()
}

impl Manifest {
    /// 清单自身必须自洽：维度声明合法、每个文件属于它所在的记录、同一文件不被引用两次、
    /// 每个增量补丁必须挂在已存在的基础区域上且代号严格递增。
    pub(super) fn validate(&self, version: u32) -> Result<(), SaveError> {
        if self.gen == 0 || self.prev.is_some_and(|p| p >= self.gen) {
            return Err(bad("代号不合法"));
        }
        if version == 2 && !self.dims.is_empty() {
            return Err(bad("清单版本与维度声明不符"));
        }
        if version == 3 && self.dims.is_empty() {
            return Err(bad("清单版本与维度声明不符"));
        }
        if self.dims.iter().any(|d| !valid_slug(d) || is_main(d)) {
            return Err(bad("维度声明不合法"));
        }
        let ok_gen = |g: Option<u64>| g.is_some_and(|g| (1..=self.gen).contains(&g));
        let mut seen = BTreeSet::new();
        let mut claim = |f: &FileRef, expect: &dyn Fn(u64) -> String, ext: &str| {
            let g = gen_in(&f.name, ext);
            let owned = ok_gen(g) && g.is_some_and(|g| expect(g) == f.name);
            if owned && seen.insert(f.name.clone()) {
                Ok(g.unwrap_or(0))
            } else {
                Err(bad(&format!("文件归属不符或重复引用：{}", f.name)))
            }
        };
        claim(&self.meta, &names::meta_name, ".txt")?;
        for (p, f) in &self.regions {
            claim(f, &|g| names::region_name(MAIN_DIM, *p, g), ".mwr")?;
        }
        for (p, deltas) in &self.region_deltas {
            if !self.regions.contains_key(p) {
                return Err(bad("增量补丁缺少基础区域"));
            }
            let mut last = 0u64;
            for f in deltas {
                let g = claim(f, &|g| names::region_delta_name(MAIN_DIM, *p, g), ".mwd")?;
                if g <= last {
                    return Err(bad("增量补丁代号未严格递增"));
                }
                last = g;
            }
        }
        for (d, f) in &self.domains {
            if !valid_domain(d) {
                return Err(bad("域名不合法"));
            }
            claim(f, &|g| names::domain_name(MAIN_DIM, d, g), ".mws")?;
        }
        for ((dim, p), f) in &self.dim_regions {
            if !self.dims.contains(dim) {
                return Err(bad("文件属于未声明的维度"));
            }
            claim(f, &|g| names::region_name(dim, *p, g), ".mwr")?;
        }
        for ((dim, p), deltas) in &self.dim_region_deltas {
            if !self.dims.contains(dim) || !self.dim_regions.contains_key(&(dim.clone(), *p)) {
                return Err(bad("维度增量补丁缺少基础区域或维度未声明"));
            }
            let mut last = 0u64;
            for f in deltas {
                let g = claim(f, &|g| names::region_delta_name(dim, *p, g), ".mwd")?;
                if g <= last {
                    return Err(bad("维度增量补丁代号未严格递增"));
                }
                last = g;
            }
        }
        for ((dim, d), f) in &self.dim_domains {
            if !self.dims.contains(dim) {
                return Err(bad("文件属于未声明的维度"));
            }
            if !valid_domain(d) {
                return Err(bad("域名不合法"));
            }
            claim(f, &|g| names::domain_name(dim, d, g), ".mws")?;
        }
        Ok(())
    }
}
