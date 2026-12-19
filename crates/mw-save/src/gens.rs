//! `DirStore` 的代文件布局：新建、打开、提交。旧布局的存档不经过这里。
//!
//! 本片只提供能力：生产代码仍新建旧布局世界，调用方迁移完成后才切换默认（见
//! `docs/design/foundation/save-pipeline.md` 第 9 节）。

use crate::error::SaveError;
use crate::generation::SaveIo;
use crate::generation::{DirIo, GenStore, Pos3};
use crate::meta::WorldMeta;
use crate::region::{self, RegionPos};
use crate::store::DirStore;
use mw_world::{BlockRegistry, NameTable};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// `world.txt` 桩的全文：版本 2，旧程序按“版本过新”拒绝，不会把新档当旧档读写。
pub const STUB: &str = "mw-world-save 2\nlayout manifest\n";

/// 一次存档批次里缓冲的内容：状态域与元数据，`flush` 时合成一代。
#[derive(Default)]
pub(crate) struct Batch {
    pub(crate) domains: BTreeMap<String, Vec<u8>>,
    pub(crate) removed: BTreeSet<String>,
    pub(crate) meta: bool,
}

/// 代文件布局的状态。
pub(crate) struct Gens {
    pub(crate) store: GenStore<DirIo>,
    pub(crate) batch: Option<Batch>,
}

/// 文本是否是代文件布局的 `world.txt` 桩。
pub fn is_stub(text: &str) -> bool {
    text == STUB
}

fn pos3(r: RegionPos) -> Pos3 {
    r
}

impl DirStore {
    /// 新建代文件布局的世界：先提交第 1 代，再写 `world.txt` 桩。目录里已有存档时报错。
    pub fn create_generational(
        dir: impl AsRef<Path>,
        registry: &dyn BlockRegistry,
        meta: WorldMeta,
    ) -> Result<Self, SaveError> {
        let dir = dir.as_ref();
        std::fs::create_dir_all(dir)?;
        if dir.join("world.txt").exists() {
            return Err(SaveError::Corrupt("目录里已有存档".into()));
        }
        let mut store = GenStore::open(DirIo::new(dir)?)?;
        let mut meta = meta;
        meta.names = NameTable::default();
        let mut out = Self::new(dir.to_path_buf(), registry, meta);
        out.remap = out.meta.names.remap_to(registry);
        let text = out.meta().to_text();
        let mut tx = store.begin_commit();
        tx.set_meta(text.into_bytes());
        tx.commit(0)?;
        crate::backup::write_atomic(&dir.join("world.txt"), STUB.as_bytes())?;
        out.gens = Some(Gens { store, batch: None });
        Ok(out)
    }

    /// 按代文件布局打开已有存档，只认最大的完整一代。
    pub(crate) fn open_generational(
        dir: &Path,
        registry: &dyn BlockRegistry,
        readonly: bool,
    ) -> Result<Self, SaveError> {
        let io = if readonly {
            DirIo::open_readonly(dir)?
        } else {
            DirIo::new(dir)?
        };
        let store = GenStore::open(io)?;
        let bytes = store
            .read_meta()?
            .ok_or_else(|| SaveError::Corrupt("代文件存档没有元数据".into()))?;
        let text =
            String::from_utf8(bytes).map_err(|_| SaveError::Corrupt("元数据不是文本".into()))?;
        let meta = WorldMeta::from_text(&text)?;
        let mut out = Self::new(dir.to_path_buf(), registry, meta);
        out.problems.extend(store.problems().iter().cloned());
        out.gens = Some(Gens { store, batch: None });
        out.readonly = readonly;
        Ok(out)
    }

    /// 是否是代文件布局。
    pub fn is_generational(&self) -> bool {
        self.gens.is_some()
    }

    /// 当前代号；旧布局为 `None`。
    pub fn generation(&self) -> Option<u64> {
        self.gens.as_ref().map(|g| g.store.generation())
    }

    /// 开始一个批次：之后的 `write_state` 和 `update_meta` 只缓冲，到 [`ChunkStore::flush`]
    /// 才和脏区块一起合成一代。旧布局下不起作用。
    ///
    /// [`ChunkStore::flush`]: crate::ChunkStore::flush
    pub fn begin_batch(&mut self) {
        if let Some(g) = self.gens.as_mut() {
            g.batch.get_or_insert_with(Batch::default);
        }
    }

    /// 放弃当前尚未提交的批次缓冲。旧布局下不起作用。
    pub fn abort_batch(&mut self) {
        if let Some(g) = self.gens.as_mut() {
            g.batch = None;
        }
    }

    /// 返回主维度某状态域在当前代清单中引用的文件名；旧布局或不存在时返回 `None`。
    pub fn domain_file_name(&self, domain: &str) -> Option<String> {
        self.gens
            .as_ref()
            .and_then(|g| g.store.manifest())
            .and_then(|m| m.domains.get(domain))
            .map(|f| f.name.clone())
    }

    /// 读代文件布局下一个区域的字节（已校验）。
    pub(crate) fn gen_region_bytes(&self, r: RegionPos) -> Result<Option<Vec<u8>>, SaveError> {
        match &self.gens {
            Some(g) => g.store.read_region(pos3(r)),
            None => Ok(None),
        }
    }

    pub(crate) fn gen_read_state(&self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        let Some(g) = &self.gens else { return Ok(None) };
        if let Some(b) = g.batch.as_ref().and_then(|b| b.domains.get(domain)) {
            return Ok(Some(b.clone()));
        }
        g.store.read_domain(domain)
    }

    pub(crate) fn gen_write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
        let g = self.gens.as_mut().expect("代文件布局");
        if let Some(b) = g.batch.as_mut() {
            b.removed.remove(domain);
            b.domains.insert(domain.to_string(), bytes.to_vec());
            return Ok(());
        }
        let mut tx = g.store.begin_commit();
        tx.put_domain(domain, bytes.to_vec());
        tx.commit(0).map(|_| ())
    }

    pub(crate) fn gen_remove_state(&mut self, domain: &str) -> Result<(), SaveError> {
        let g = self.gens.as_mut().expect("代文件布局");
        if let Some(b) = g.batch.as_mut() {
            b.domains.remove(domain);
            b.removed.insert(domain.to_string());
            return Ok(());
        }
        let mut tx = g.store.begin_commit();
        tx.remove_domain(domain);
        tx.commit(0).map(|_| ())
    }

    /// 改了元数据：批次里只做标记，批次外立即提交一代。
    pub(crate) fn gen_meta_changed(&mut self) -> Result<(), SaveError> {
        let text = self.meta().to_text();
        let g = self.gens.as_mut().expect("代文件布局");
        if let Some(b) = g.batch.as_mut() {
            b.meta = true;
            return Ok(());
        }
        let mut tx = g.store.begin_commit();
        tx.set_meta(text.into_bytes());
        tx.commit(0).map(|_| ())
    }

    /// 把脏区域、缓冲的域和元数据合成一代提交。
    pub(crate) fn gen_flush(&mut self) -> Result<(), SaveError> {
        let dirty: Vec<RegionPos> = self.dirty.iter().copied().collect();
        let mut regions = Vec::new();
        for r in dirty {
            let entries = self.ensure_region(r)?;
            regions.push((r, region::encode(entries)));
        }
        let meta_text = self.meta().to_text();
        let g = self.gens.as_mut().expect("代文件布局");
        let batch = g.batch.take();
        let mut tx = g.store.begin_commit();
        // 名称表可能在打开时追加了新方块名，元数据每次一起提交，保证引用它们的区域不会先于它落盘。
        tx.set_meta(meta_text.into_bytes());
        for (r, bytes) in regions {
            tx.put_region(pos3(r), bytes);
        }
        if let Some(b) = &batch {
            for d in &b.removed {
                tx.remove_domain(d);
            }
            for (d, bytes) in &b.domains {
                tx.put_domain(d, bytes.clone());
            }
        }
        if let Err(e) = tx.commit(0) {
            g.batch = batch;
            return Err(e);
        }
        self.dirty.clear();
        Ok(())
    }
}

/// 读存档目录的世界元数据：旧布局读 `world.txt`，代文件布局读最新完整一代的元数据。
/// 全程只读，不创建目录或修改文件。
pub fn read_world_meta(dir: &Path) -> Result<WorldMeta, SaveError> {
    let text = std::fs::read_to_string(dir.join("world.txt"))?;
    if !is_stub(&text) {
        return WorldMeta::from_text(&text);
    }
    let store = GenStore::open(DirIo::open_readonly(dir)?)?;
    let bytes = store
        .read_meta()?
        .ok_or_else(|| SaveError::Corrupt("代文件存档没有元数据".into()))?;
    let text = String::from_utf8(bytes).map_err(|_| SaveError::Corrupt("元数据不是文本".into()))?;
    WorldMeta::from_text(&text)
}

/// 改写世界元数据：旧布局原子改 `world.txt`，代文件布局提交新的一代。
pub(crate) fn write_world_meta(dir: &Path, meta: &WorldMeta) -> Result<(), SaveError> {
    let text = std::fs::read_to_string(dir.join("world.txt"))?;
    if !is_stub(&text) {
        return crate::backup::write_atomic(&dir.join("world.txt"), meta.to_text().as_bytes());
    }
    let mut store = GenStore::open(DirIo::new(dir)?)?;
    let mut tx = store.begin_commit();
    tx.set_meta(meta.to_text().into_bytes());
    tx.commit(0).map(|_| ())
}

/// 代文件布局下，备份只需要的文件名：当前代清单、它引用的全部文件和桩。
/// 旧布局，或存档已经读不出（备份要尽力保住现场，此时整目录复制）返回 `None`。
pub(crate) fn current_files(dir: &Path) -> Option<BTreeSet<String>> {
    let text = std::fs::read_to_string(dir.join("world.txt")).ok()?;
    if !is_stub(&text) {
        return None;
    }
    let store = GenStore::open(DirIo::open_readonly(dir).ok()?).ok()?;
    let m = store.manifest()?;
    let mut names: BTreeSet<String> = BTreeSet::from(["world.txt".to_string()]);
    names.insert(format!("save.{}.manifest", m.gen));
    names.extend(m.files().map(String::from));
    Some(names)
}

impl DirStore {
    /// 另存代文件布局世界的已落盘地形：把当前代的区域和状态域提交成新目录的第 1 代。
    pub(crate) fn fork_generational(&self, out: &mut Self) -> Result<(), SaveError> {
        let src = self.gens.as_ref().expect("代文件布局");
        let mut store = GenStore::open(DirIo::new(&out.dir)?)?;
        let mut tx = store.begin_commit();
        tx.set_meta(out.meta.to_text().into_bytes());
        if let Some(m) = src.store.manifest() {
            for r in m.regions.keys() {
                if let Some(b) = src.store.read_region(*r)? {
                    tx.put_region(*r, b);
                }
            }
            for d in m.domains.keys() {
                if let Some(b) = src.store.read_domain(d)? {
                    tx.put_domain(d, b);
                }
            }
            // 额外维度：声明（含空维度）、区域和状态域都要带走。
            for dim in &m.dims {
                tx.declare_dim(dim);
            }
            for (dim, r) in m.dim_regions.keys() {
                if let Some(b) = src.store.read_region_in(dim, *r)? {
                    tx.put_region_in(dim, *r, b);
                }
            }
            for (dim, d) in m.dim_domains.keys() {
                if let Some(b) = src.store.read_domain_in(dim, d)? {
                    tx.put_domain_in(dim, d, b);
                }
            }
        }
        tx.commit(0)?;
        crate::backup::write_atomic(&out.dir.join("world.txt"), STUB.as_bytes())?;
        DirIo::new(&out.dir)?.fsync_dir()?;
        out.gens = Some(Gens { store, batch: None });
        Ok(())
    }
}
