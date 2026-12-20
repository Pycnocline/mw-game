//! 非主维度的存取：与主维度共用同一个 `DirStore`、同一份清单、同一次提交。
//!
//! 调用方用 [`DirStore::in_dimension`] 把存储临时“指向”某个维度：作用域内所有区块与状态域的读写
//! 都落在该维度的命名空间，主维度的文件名与清单行不受影响。`flush`、批次与后台写盘一并带上各维度，
//! 因此所有维度与玩家状态在同一代原子提交。

use crate::codec::{decode_chunk, encode_chunk};
use crate::error::SaveError;
use crate::generation::{valid_slug, MAIN_DIM};
use crate::region::{self, Entries, RegionPos};
use crate::store::DirStore;
use mw_world::{BlockId, Chunk, ChunkPos};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

/// 一个非主维度已解码的区域缓存与脏标记。
#[derive(Default)]
pub(crate) struct DimRegions {
    pub(crate) regions: HashMap<RegionPos, Entries>,
    pub(crate) staged: HashMap<RegionPos, Entries>,
    pub(crate) dirty: BTreeSet<RegionPos>,
}

/// `DirStore` 里与非主维度有关的全部状态。
#[derive(Default)]
pub(crate) struct DimState {
    pub(crate) scope: Option<Arc<str>>,
    pub(crate) data: BTreeMap<String, DimRegions>,
    pub(crate) declared: BTreeSet<String>,
}

fn bad(what: String) -> SaveError {
    SaveError::Corrupt(what)
}

impl DirStore {
    /// 在非主维度 `slug`（`FileSlug`）的作用域里运行 `f`：期间 [`ChunkStore`](crate::ChunkStore) 与
    /// [`StateStore`](crate::StateStore) 的读写都针对该维度。传主维度的 slug 等于不切换。
    /// 只在持有存储可变引用时进入，作用域不会泄漏到别的线程。
    pub fn in_dimension<R>(&mut self, slug: &str, f: impl FnOnce(&mut Self) -> R) -> R {
        let next = (slug != MAIN_DIM).then(|| Arc::<str>::from(slug));
        let prev = std::mem::replace(&mut self.dimx.scope, next);
        let out = f(self);
        self.dimx.scope = prev;
        out
    }

    /// 声明一个非主维度，随下一代提交写进清单，没有文件的空维度也保留。要求代文件布局。
    pub fn declare_dimension(&mut self, slug: &str) -> Result<(), SaveError> {
        self.ensure_writable()?;
        if !valid_slug(slug) || slug == MAIN_DIM {
            return Err(bad(format!("维度名不合法：{slug}")));
        }
        if self.gens.is_none() {
            return Err(bad("旧布局不支持额外维度".into()));
        }
        if !self.committed_dims().contains(slug) {
            self.dimx.declared.insert(slug.to_string());
        }
        self.dimx.data.entry(slug.to_string()).or_default();
        Ok(())
    }

    /// 已提交或已声明的非主维度，升序。
    pub fn dimension_slugs(&self) -> Vec<String> {
        let mut all = self.committed_dims();
        all.extend(self.dimx.declared.iter().cloned());
        all.into_iter().collect()
    }

    fn committed_dims(&self) -> BTreeSet<String> {
        if let Some(bg) = &self.bg {
            return bg
                .saver
                .latest_manifest()
                .map_or_else(BTreeSet::new, |m| m.dims.clone());
        }
        self.gens
            .as_ref()
            .and_then(|g| g.store.manifest())
            .map_or_else(BTreeSet::new, |m| m.dims.clone())
    }

    pub(crate) fn dim_scope(&self) -> Option<Arc<str>> {
        self.dimx.scope.clone()
    }

    /// 在非主维度作用域里，旧布局没有维度命名空间，不能退回主维度的文件。
    pub(crate) fn dim_requires_generational(&self) -> Result<(), SaveError> {
        match (self.dimx.scope.is_some(), self.gens.is_some()) {
            (true, false) => Err(bad("旧布局不支持额外维度".into())),
            _ => Ok(()),
        }
    }

    fn dim_check(&self, d: &str) -> Result<(), SaveError> {
        match (self.gens.is_some(), valid_slug(d)) {
            (true, true) => Ok(()),
            (false, _) => Err(bad("旧布局不支持额外维度".into())),
            _ => Err(bad(format!("维度名不合法：{d}"))),
        }
    }

    /// 已提交（后台模式含暂存）的区域文件字节。
    fn dim_region_bytes(&self, d: &str, r: RegionPos) -> Result<Option<Vec<u8>>, SaveError> {
        if let Some(bg) = &self.bg {
            if let Some(b) = bg.saver.staged_dim_region(d, r) {
                return Ok(Some(b.to_vec()));
            }
            return bg.reader.dim_region_bytes(d, r);
        }
        match &self.gens {
            Some(g) => g.store.read_region_in(d, r),
            None => Ok(None),
        }
    }

    fn dim_ensure_region(&mut self, d: &str, r: RegionPos) -> Result<&mut Entries, SaveError> {
        self.dim_check(d)?;
        if !self
            .dimx
            .data
            .get(d)
            .is_some_and(|x| x.regions.contains_key(&r))
        {
            let bytes = self.dim_region_bytes(d, r)?;
            let mut entries = match bytes.map(|b| region::decode(&b)) {
                Some(Ok(e)) => e,
                Some(Err(e)) => {
                    self.problems
                        .push(format!("{d} {}：{e}", region::file_name(r)));
                    Entries::new()
                }
                None => Entries::new(),
            };
            let x = self.dimx.data.entry(d.to_string()).or_default();
            if let Some(staged) = x.staged.remove(&r) {
                entries.extend(staged);
            }
            x.regions.insert(r, entries);
        }
        Ok(self
            .dimx
            .data
            .get_mut(d)
            .and_then(|x| x.regions.get_mut(&r))
            .expect("刚载入"))
    }

    pub(crate) fn dim_get(&mut self, d: &str, pos: ChunkPos) -> Result<Option<Chunk>, SaveError> {
        let remap = self.remap.clone();
        let entries = self.dim_ensure_region(d, region::region_of(pos))?;
        let Some(bytes) = entries.get(&pos) else {
            return Ok(None);
        };
        decode_chunk(bytes, &remap).map(Some).inspect_err(|e| {
            self.problems.push(format!("{d} 区块 {pos:?}：{e}"));
        })
    }

    pub(crate) fn dim_put(&mut self, d: &str, pos: ChunkPos, chunk: &Chunk) {
        let table = self.to_saved.clone();
        let to_saved = move |id: BlockId| table.get(id.0 as usize).copied().unwrap_or(id);
        let encoded = encode_chunk(chunk, &to_saved);
        let r = region::region_of(pos);
        match self.dim_ensure_region(d, r) {
            Ok(entries) => {
                entries.insert(pos, encoded);
            }
            Err(_) => {
                let x = self.dimx.data.entry(d.to_string()).or_default();
                x.staged.entry(r).or_default().insert(pos, encoded);
            }
        }
        self.dimx
            .data
            .entry(d.to_string())
            .or_default()
            .dirty
            .insert(r);
    }

    /// 只读查询某区域，缓存里有就借用，没有就解码一份临时的。
    pub(crate) fn dim_checked_region(
        &self,
        d: &str,
        r: RegionPos,
    ) -> Result<Option<Cow<'_, Entries>>, SaveError> {
        if let Some(e) = self.dimx.data.get(d).and_then(|x| x.regions.get(&r)) {
            return Ok(Some(Cow::Borrowed(e)));
        }
        let Some(bytes) = self.dim_region_bytes(d, r)? else {
            return Ok(None);
        };
        Ok(Some(Cow::Owned(region::decode(&bytes)?)))
    }

    pub(crate) fn dim_read_state(&self, d: &str, name: &str) -> Result<Option<Vec<u8>>, SaveError> {
        self.dim_check(d)?;
        let key = (d.to_string(), name.to_string());
        if let Some(b) = self.gens.as_ref().and_then(|g| g.batch.as_ref()) {
            if b.dim_removed.contains(&key) {
                return Ok(None);
            }
            if let Some(v) = b.dim_domains.get(&key) {
                return Ok(Some(v.clone()));
            }
        }
        if let Some(bg) = &self.bg {
            return match bg.saver.staged_dim_domain(d, name) {
                Some(staged) => Ok(staged.map(|b| b.to_vec())),
                None => bg.reader.dim_domain_bytes(d, name),
            };
        }
        match &self.gens {
            Some(g) => g.store.read_domain_in(d, name),
            None => Ok(None),
        }
    }

    pub(crate) fn dim_write_state(
        &mut self,
        d: &str,
        name: &str,
        bytes: &[u8],
    ) -> Result<(), SaveError> {
        self.dim_check(d)?;
        let key = (d.to_string(), name.to_string());
        let g = self.gens.as_mut().expect("代文件布局");
        if let Some(b) = g.batch.as_mut() {
            b.dim_removed.remove(&key);
            b.dim_domains.insert(key, bytes.to_vec());
            return Ok(());
        }
        if let Some(bg) = self.bg.as_mut() {
            bg.saver.stage_dim_domain(d, name, Arc::from(bytes));
            return self.kick();
        }
        let mut tx = g.store.begin_commit();
        tx.put_domain_in(d, name, bytes.to_vec());
        tx.commit(0).map(|_| ())
    }

    pub(crate) fn dim_remove_state(&mut self, d: &str, name: &str) -> Result<(), SaveError> {
        self.dim_check(d)?;
        let key = (d.to_string(), name.to_string());
        let g = self.gens.as_mut().expect("代文件布局");
        if let Some(b) = g.batch.as_mut() {
            b.dim_domains.remove(&key);
            b.dim_removed.insert(key);
            return Ok(());
        }
        if let Some(bg) = self.bg.as_mut() {
            bg.saver.stage_dim_remove(d, name);
            return self.kick();
        }
        let mut tx = g.store.begin_commit();
        tx.remove_domain_in(d, name);
        tx.commit(0).map(|_| ())
    }

    pub(crate) fn dim_domain_file(&self, d: &str, name: &str) -> Option<String> {
        let key = (d.to_string(), name.to_string());
        let m = match &self.bg {
            Some(bg) => bg.saver.latest_manifest()?,
            None => Arc::new(self.gens.as_ref()?.store.manifest()?.clone()),
        };
        m.dim_domains.get(&key).map(|f| f.name.clone())
    }
}
