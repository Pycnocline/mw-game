//! 一次提交：写新文件、改名、最后写清单。清单出现之前，新一代对读档不可见。

use super::commit_io::{raise_stub, write_generation, Staging};
use super::io::SaveIo;
use super::manifest::{FileRef, Manifest};
use super::names::{self, is_main, valid_domain, valid_slug, Pos3, MAIN_DIM};
use super::store::GenStore;
use crate::checksum::ChecksumAlgo;
use crate::error::SaveError;
use std::collections::{BTreeMap, BTreeSet};

/// 待提交的一代。只有 [`CommitTx::commit`] 成功返回，这一代才算存在。
///
/// 不带 `_in` 的方法作用于主维度 [`MAIN_DIM`]；带 `_in` 的方法指定维度的 `FileSlug`。
pub struct CommitTx<'a, Io: SaveIo> {
    store: &'a mut GenStore<Io>,
    meta: Option<Vec<u8>>,
    regions: BTreeMap<(String, Pos3), Vec<u8>>,
    region_deltas: BTreeMap<(String, Pos3), Vec<u8>>,
    domains: BTreeMap<(String, String), Vec<u8>>,
    removed: BTreeSet<(String, String)>,
    dims: BTreeSet<String>,
}

impl<Io: SaveIo> GenStore<Io> {
    /// 开始一次提交。
    pub fn begin_commit(&mut self) -> CommitTx<'_, Io> {
        CommitTx {
            store: self,
            meta: None,
            regions: BTreeMap::new(),
            region_deltas: BTreeMap::new(),
            domains: BTreeMap::new(),
            removed: BTreeSet::new(),
            dims: BTreeSet::new(),
        }
    }
}

impl<Io: SaveIo> CommitTx<'_, Io> {
    /// 本代的世界元数据；不设置就沿用上一代。
    pub fn set_meta(&mut self, bytes: Vec<u8>) -> &mut Self {
        self.meta = Some(bytes);
        self
    }

    /// 声明一个非主维度（`FileSlug`）。往维度里写文件时会自动声明，空维度需要显式声明。
    pub fn declare_dim(&mut self, dim: &str) -> &mut Self {
        self.dims.insert(dim.to_string());
        self
    }

    /// 写主维度一个基础区域文件的完整内容（会清空该区域的旧增量补丁链）。
    pub fn put_region(&mut self, pos: Pos3, bytes: Vec<u8>) -> &mut Self {
        self.put_region_in(MAIN_DIM, pos, bytes)
    }

    /// 写指定维度一个基础区域文件的完整内容（会清空该区域的旧增量补丁链）。
    pub fn put_region_in(&mut self, dim: &str, pos: Pos3, bytes: Vec<u8>) -> &mut Self {
        let key = (dim.to_string(), pos);
        self.region_deltas.remove(&key);
        self.regions.insert(key, bytes);
        self
    }

    /// 追加主维度一个区域的增量补丁文件（须已有基础区域）。
    pub fn put_region_delta(&mut self, pos: Pos3, bytes: Vec<u8>) -> &mut Self {
        self.put_region_delta_in(MAIN_DIM, pos, bytes)
    }

    /// 追加指定维度一个区域的增量补丁文件（须已有基础区域）。
    pub fn put_region_delta_in(&mut self, dim: &str, pos: Pos3, bytes: Vec<u8>) -> &mut Self {
        let key = (dim.to_string(), pos);
        if !self.regions.contains_key(&key) {
            self.region_deltas.insert(key, bytes);
        }
        self
    }

    /// 写主维度的一个状态域。与上一代字节完全相同时不会产生新文件。
    pub fn put_domain(&mut self, domain: &str, bytes: Vec<u8>) -> &mut Self {
        self.put_domain_in(MAIN_DIM, domain, bytes)
    }

    /// 写指定维度的一个状态域。
    pub fn put_domain_in(&mut self, dim: &str, domain: &str, bytes: Vec<u8>) -> &mut Self {
        let key = (dim.to_string(), domain.to_string());
        self.removed.remove(&key);
        self.domains.insert(key, bytes);
        self
    }

    /// 显式删除主维度的一个状态域。没有被覆盖的域默认继承上一代。
    pub fn remove_domain(&mut self, domain: &str) -> &mut Self {
        self.remove_domain_in(MAIN_DIM, domain)
    }

    /// 显式删除指定维度的一个状态域。
    pub fn remove_domain_in(&mut self, dim: &str, domain: &str) -> &mut Self {
        let key = (dim.to_string(), domain.to_string());
        self.domains.remove(&key);
        self.removed.insert(key);
        self
    }

    /// 提交。没有任何实际变化时不产生新一代，返回当前代号。
    pub fn commit(self, time_ms: u64) -> Result<u64, SaveError> {
        let Self {
            store,
            meta,
            regions,
            region_deltas,
            domains,
            removed,
            dims,
        } = self;
        let bad = |what: String| SaveError::Corrupt(what);
        for d in regions
            .keys()
            .map(|k| &k.0)
            .chain(region_deltas.keys().map(|k| &k.0))
            .chain(domains.keys().map(|k| &k.0))
            .chain(&dims)
        {
            if !valid_slug(d) {
                return Err(bad(format!("维度名不合法：{d}")));
            }
        }
        if let Some(((_, d), _)) = domains.iter().find(|((_, d), _)| !valid_domain(d)) {
            return Err(bad(format!("域名不合法：{d}")));
        }
        let cur = store.cur.clone();
        let gen = store.next_gen;
        let mut next = match &cur {
            Some(m) => Manifest {
                gen,
                prev: Some(m.gen),
                time_ms,
                algo: ChecksumAlgo::Fast64,
                ..m.clone()
            },
            None => {
                let m = meta
                    .as_ref()
                    .ok_or_else(|| bad("首代必须带元数据".into()))?;
                Manifest {
                    gen,
                    prev: None,
                    time_ms,
                    algo: ChecksumAlgo::Fast64,
                    meta: FileRef::of(names::meta_name(gen), m),
                    regions: BTreeMap::new(),
                    region_deltas: BTreeMap::new(),
                    domains: BTreeMap::new(),
                    dims: BTreeSet::new(),
                    dim_regions: BTreeMap::new(),
                    dim_region_deltas: BTreeMap::new(),
                    dim_domains: BTreeMap::new(),
                }
            }
        };
        let mut st = Staging {
            io: &store.io,
            files: Vec::new(),
            changed: cur.is_none(),
        };
        if cur.is_none() {
            st.files
                .push((next.meta.name.clone(), meta.clone().unwrap_or_default()));
        } else if let Some(m) = meta {
            if !st.same(cur.as_ref().map(|c| &c.meta), &m)? {
                next.meta = FileRef::of(names::meta_name(gen), &m);
                st.add(next.meta.name.clone(), m);
            }
        }
        for ((dim, pos), bytes) in regions {
            let name = names::region_name(&dim, pos, gen);
            if is_main(&dim) {
                let had_deltas = next.region_deltas.contains_key(&pos);
                if had_deltas || !st.same(next.regions.get(&pos), &bytes)? {
                    next.region_deltas.remove(&pos);
                    next.regions.insert(pos, FileRef::of(name.clone(), &bytes));
                    st.add(name, bytes);
                }
            } else {
                next.dims.insert(dim.clone());
                let key = (dim, pos);
                let had_deltas = next.dim_region_deltas.contains_key(&key);
                if had_deltas || !st.same(next.dim_regions.get(&key), &bytes)? {
                    next.dim_region_deltas.remove(&key);
                    next.dim_regions
                        .insert(key, FileRef::of(name.clone(), &bytes));
                    st.add(name, bytes);
                }
            }
        }
        for ((dim, pos), bytes) in region_deltas {
            let name = names::region_delta_name(&dim, pos, gen);
            if is_main(&dim) {
                if !next.regions.contains_key(&pos) {
                    return Err(bad("增量补丁缺少基础区域".into()));
                }
                next.region_deltas
                    .entry(pos)
                    .or_default()
                    .push(FileRef::of(name.clone(), &bytes));
                st.add(name, bytes);
            } else {
                let key = (dim.clone(), pos);
                if !next.dim_regions.contains_key(&key) {
                    return Err(bad("维度增量补丁缺少基础区域".into()));
                }
                next.dims.insert(dim);
                next.dim_region_deltas
                    .entry(key)
                    .or_default()
                    .push(FileRef::of(name.clone(), &bytes));
                st.add(name, bytes);
            }
        }
        for ((dim, d), bytes) in domains {
            let name = names::domain_name(&dim, &d, gen);
            if is_main(&dim) {
                st.update(&mut next.domains, d, name, bytes)?;
            } else {
                next.dims.insert(dim.clone());
                st.update(&mut next.dim_domains, (dim, d), name, bytes)?;
            }
        }
        for (dim, d) in removed {
            st.changed |= if is_main(&dim) {
                next.domains.remove(&d).is_some()
            } else {
                next.dim_domains.remove(&(dim, d)).is_some()
            };
        }
        for d in dims.into_iter().filter(|d| !is_main(d)) {
            st.changed |= next.dims.insert(d);
        }
        let (staged, changed) = (st.files, st.changed);
        if !changed {
            return Ok(store.generation());
        }
        if !next.dims.is_empty() {
            raise_stub(&mut store.io)?;
        }
        write_generation(&mut store.io, &staged, &next)?;
        store.prev = cur;
        store.cur = Some(next);
        store.next_gen = gen + 1;
        if let Err(e) = store.cleanup_orphans() {
            store.problems.push(format!("回收旧代失败：{e}"));
        }
        Ok(gen)
    }
}
