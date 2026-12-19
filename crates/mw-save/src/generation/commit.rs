//! 一次提交：写新文件、改名、最后写清单。清单出现之前，新一代对读档不可见。

use super::io::SaveIo;
use super::manifest::{FileRef, Manifest};
use super::names::{self, Pos3};
use super::store::GenStore;
use crate::error::SaveError;
use std::collections::{BTreeMap, BTreeSet};

/// 待提交的一代。只有 [`CommitTx::commit`] 成功返回，这一代才算存在。
pub struct CommitTx<'a, Io: SaveIo> {
    store: &'a mut GenStore<Io>,
    meta: Option<Vec<u8>>,
    regions: BTreeMap<Pos3, Vec<u8>>,
    domains: BTreeMap<String, Vec<u8>>,
    removed: BTreeSet<String>,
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
        }
    }
}

impl<Io: SaveIo> CommitTx<'_, Io> {
    /// 本代的世界元数据；不设置就沿用上一代。
    pub fn set_meta(&mut self, bytes: Vec<u8>) -> &mut Self {
        self.meta = Some(bytes);
        self
    }

    /// 写一个区域文件的完整内容。
    pub fn put_region(&mut self, pos: Pos3, bytes: Vec<u8>) -> &mut Self {
        self.regions.insert(pos, bytes);
        self
    }

    /// 写一个状态域。与上一代字节完全相同时不会产生新文件。
    pub fn put_domain(&mut self, domain: &str, bytes: Vec<u8>) -> &mut Self {
        self.removed.remove(domain);
        self.domains.insert(domain.to_string(), bytes);
        self
    }

    /// 显式删除一个状态域。没有被覆盖的域默认继承上一代。
    pub fn remove_domain(&mut self, domain: &str) -> &mut Self {
        self.domains.remove(domain);
        self.removed.insert(domain.to_string());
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
        } = self;
        let cur = store.cur.clone();
        let gen = store.next_gen;
        let same = |old: Option<&FileRef>, bytes: &[u8], io: &Io| -> Result<bool, SaveError> {
            let Some(f) = old else { return Ok(false) };
            let eq = f.len == bytes.len() as u64
                && f.sum == FileRef::of(String::new(), bytes).sum
                && io.read(&f.name)? == bytes;
            Ok(eq)
        };
        // 继承上一代，只为真正变化的内容写新文件。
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
                    .ok_or_else(|| SaveError::Corrupt("首代必须带元数据".into()))?;
                Manifest {
                    gen,
                    prev: None,
                    time_ms,
                    meta: FileRef::of(names::meta_name(gen), m),
                    regions: BTreeMap::new(),
                    domains: BTreeMap::new(),
                }
            }
        };
        let mut staged: Vec<(String, Vec<u8>)> = Vec::new();
        let mut changed = cur.is_none();
        if cur.is_none() {
            staged.push((next.meta.name.clone(), meta.clone().unwrap_or_default()));
        } else if let Some(m) = meta {
            if !same(cur.as_ref().map(|c| &c.meta), &m, &store.io)? {
                next.meta = FileRef::of(names::meta_name(gen), &m);
                staged.push((next.meta.name.clone(), m));
                changed = true;
            }
        }
        for (pos, bytes) in regions {
            if same(next.regions.get(&pos), &bytes, &store.io)? {
                continue;
            }
            let f = FileRef::of(names::region_name(pos, gen), &bytes);
            staged.push((f.name.clone(), bytes));
            next.regions.insert(pos, f);
            changed = true;
        }
        for (d, bytes) in domains {
            if same(next.domains.get(&d), &bytes, &store.io)? {
                continue;
            }
            let f = FileRef::of(names::domain_name(&d, gen), &bytes);
            staged.push((f.name.clone(), bytes));
            next.domains.insert(d, f);
            changed = true;
        }
        for d in removed {
            changed |= next.domains.remove(&d).is_some();
        }
        if !changed {
            return Ok(store.generation());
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
