//! 一次提交：写新文件、改名、最后写清单。清单出现之前，新一代对读档不可见。

use super::io::SaveIo;
use super::manifest::{FileRef, Manifest};
use super::names::{self, is_main, valid_domain, valid_slug, Pos3, MAIN_DIM};
use super::store::GenStore;
use crate::error::SaveError;
use crate::gens::{STUB, STUB_DIMS};
use std::collections::{BTreeMap, BTreeSet};

const STUB_FILE: &str = "world.txt";

/// 待提交的一代。只有 [`CommitTx::commit`] 成功返回，这一代才算存在。
///
/// 不带 `_in` 的方法作用于主维度 [`MAIN_DIM`]；带 `_in` 的方法指定维度的 `FileSlug`。
pub struct CommitTx<'a, Io: SaveIo> {
    store: &'a mut GenStore<Io>,
    meta: Option<Vec<u8>>,
    regions: BTreeMap<(String, Pos3), Vec<u8>>,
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

    /// 写主维度一个区域文件的完整内容。
    pub fn put_region(&mut self, pos: Pos3, bytes: Vec<u8>) -> &mut Self {
        self.put_region_in(MAIN_DIM, pos, bytes)
    }

    /// 写指定维度一个区域文件的完整内容。
    pub fn put_region_in(&mut self, dim: &str, pos: Pos3, bytes: Vec<u8>) -> &mut Self {
        self.regions.insert((dim.to_string(), pos), bytes);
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
            domains,
            removed,
            dims,
        } = self;
        let bad = |what: String| SaveError::Corrupt(what);
        for d in regions
            .keys()
            .map(|k| &k.0)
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
                    meta: FileRef::of(names::meta_name(gen), m),
                    regions: BTreeMap::new(),
                    domains: BTreeMap::new(),
                    dims: BTreeSet::new(),
                    dim_regions: BTreeMap::new(),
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
                st.update(&mut next.regions, pos, name, bytes)?;
            } else {
                next.dims.insert(dim.clone());
                st.update(&mut next.dim_regions, (dim, pos), name, bytes)?;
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

/// 一次提交里“哪些文件真的变了”的记录：与上一代字节相同的不写新文件。
struct Staging<'a, Io: SaveIo> {
    io: &'a Io,
    files: Vec<(String, Vec<u8>)>,
    changed: bool,
}

impl<Io: SaveIo> Staging<'_, Io> {
    fn same(&self, old: Option<&FileRef>, bytes: &[u8]) -> Result<bool, SaveError> {
        let Some(f) = old else { return Ok(false) };
        Ok(f.len == bytes.len() as u64
            && f.sum == FileRef::of(String::new(), bytes).sum
            && self.io.read(&f.name)? == bytes)
    }

    fn add(&mut self, name: String, bytes: Vec<u8>) {
        self.files.push((name, bytes));
        self.changed = true;
    }

    fn update<K: Ord>(
        &mut self,
        map: &mut BTreeMap<K, FileRef>,
        key: K,
        name: String,
        bytes: Vec<u8>,
    ) -> Result<(), SaveError> {
        if self.same(map.get(&key), &bytes)? {
            return Ok(());
        }
        map.insert(key, FileRef::of(name.clone(), &bytes));
        self.add(name, bytes);
        Ok(())
    }
}

/// 提交顺序：全部新文件写临时名并各自 fsync，改成最终名，同步目录；
/// 再写清单临时文件、fsync、改名、同步目录。清单改名之后新一代才存在。
fn write_generation(
    io: &mut impl SaveIo,
    files: &[(String, Vec<u8>)],
    m: &Manifest,
) -> Result<(), SaveError> {
    let tmp = |n: &str| format!("{n}.tmp");
    for (name, bytes) in files {
        io.write_file(&tmp(name), bytes)?;
        io.fsync_file(&tmp(name))?;
    }
    for (name, _) in files {
        io.rename(&tmp(name), name)?;
    }
    io.fsync_dir()?;
    let mname = names::manifest_name(m.gen);
    io.write_file(&tmp(&mname), m.to_text().as_bytes())?;
    io.fsync_file(&tmp(&mname))?;
    io.rename(&tmp(&mname), &mname)?;
    io.fsync_dir()
}

/// 清单要出现额外维度（版本 3）之前，先把 `world.txt` 桩升到版本 3 并落盘。
/// 开发期旧程序把读不懂的清单当损坏、退回上一代再覆盖；读到版本 3 的桩会直接拒绝打开。
/// 桩先于清单落盘：中途崩溃只会留下“版本 3 桩 + 旧清单”，新程序照常读。没有桩（纯 `GenStore`）不处理。
fn raise_stub(io: &mut impl SaveIo) -> Result<(), SaveError> {
    if io.len(STUB_FILE)?.is_none() || io.read(STUB_FILE)? != STUB.as_bytes() {
        return Ok(());
    }
    let tmp = format!("{STUB_FILE}.tmp");
    io.write_file(&tmp, STUB_DIMS.as_bytes())?;
    io.fsync_file(&tmp)?;
    io.replace(&tmp, STUB_FILE)?;
    io.fsync_dir()
}
