//! 区块存储接口与目录存档实现。

use crate::backup::write_atomic;
use crate::codec::decode_chunk;
use crate::error::SaveError;
use crate::meta::WorldMeta;
use crate::region::{self, Entries, RegionPos};
use mw_world::{BlockId, BlockRegistry, Chunk, ChunkPos, IdRemap, NameTable};
use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

/// 改过的区块的存放处。实现可以换成数据库、网络等，调用方只依赖这个接口。
pub trait ChunkStore {
    /// 读一个区块。从没存过返回 `None`。
    fn get(&mut self, pos: ChunkPos) -> Result<Option<Chunk>, SaveError>;
    /// 写一个区块。立刻能被 `get` 读到，落盘由 [`ChunkStore::flush`] 完成。
    fn put(&mut self, pos: ChunkPos, chunk: &Chunk);
    /// 把还没落盘的区块写到存储里。
    fn flush(&mut self) -> Result<(), SaveError>;
}

pub(crate) const MAX_CACHED_REGIONS: usize = 64; // flush 后最多留在内存的已解码区域数

/// 目录存档：`world.txt` 加若干区域文件。区域文件整体改写，先写临时文件再换名。
pub struct DirStore {
    pub(crate) dir: PathBuf,
    pub(crate) meta: WorldMeta,
    pub(crate) remap: IdRemap,
    /// 当前编号到存档编号。存档名称表只增不改，新方块追加在末尾。
    pub(crate) to_saved: Vec<BlockId>,
    pub(crate) regions: HashMap<RegionPos, Entries>,
    /// 读取原区域文件失败时暂存的新写入，待恢复可读后合并，避免空表覆写已有区块。
    pub(crate) staged: HashMap<RegionPos, Entries>,
    pub(crate) dirty: BTreeSet<RegionPos>,
    /// 最近一次写入 world.txt 的内容；打开存档时为空，首次 flush 会写一次。
    pub(crate) meta_disk: Option<String>,
    pub(crate) problems: Vec<String>,
    /// 代文件布局的状态；旧布局为 `None`。
    pub(crate) gens: Option<crate::gens::Gens>,
}

impl DirStore {
    /// 新建存档目录并写入元数据。目录里已有存档时报错，不覆盖。
    pub fn create(
        dir: impl Into<PathBuf>,
        registry: &dyn BlockRegistry,
        mut meta: WorldMeta,
    ) -> Result<Self, SaveError> {
        let dir = dir.into();
        fs::create_dir_all(&dir)?;
        if dir.join("world.txt").exists() {
            return Err(SaveError::Corrupt("目录里已有存档".into()));
        }
        meta.names = NameTable::default();
        let mut store = Self::new(dir, registry, meta);
        // 新建存档没有旧区域文件，之后写入的区块都按新表编码；避免同会话驱逐后重载全变空气。
        store.remap = store.meta.names.remap_to(registry);
        store.persist_meta()?;
        Ok(store)
    }

    /// 打开已有存档，按名称把存档编号换成 `registry` 的当前编号。
    pub fn open(dir: impl Into<PathBuf>, registry: &dyn BlockRegistry) -> Result<Self, SaveError> {
        let dir = dir.into();
        let text = fs::read_to_string(dir.join("world.txt"))?;
        if crate::gens::is_stub(&text) {
            return Self::open_generational(&dir, registry);
        }
        let meta = WorldMeta::from_text(&text)?;
        Ok(Self::new(dir, registry, meta))
    }

    pub(crate) fn new(dir: PathBuf, registry: &dyn BlockRegistry, mut meta: WorldMeta) -> Self {
        let remap = meta.names.remap_to(registry);
        let mut table: Vec<String> = meta.names.names().to_vec();
        let to_saved = (0..registry.len() as u32)
            .map(|i| {
                let name = registry
                    .def(BlockId(i))
                    .map_or_else(String::new, |d| d.name.clone());
                let at = table.iter().position(|n| *n == name).unwrap_or_else(|| {
                    table.push(name);
                    table.len() - 1
                });
                BlockId(at as u32)
            })
            .collect();
        meta.names = NameTable::from_names(table);
        DirStore {
            dir,
            meta,
            remap,
            to_saved,
            regions: HashMap::new(),
            staged: HashMap::new(),
            dirty: BTreeSet::new(),
            meta_disk: None,
            problems: Vec::new(),
            gens: None,
        }
    }

    /// 只读查询。仅在文件不存在或区域中没有该区块时返回空，损坏文件原样保留。
    pub fn read_checked(&self, pos: ChunkPos) -> Result<Option<Chunk>, SaveError> {
        let r = region::region_of(pos);
        let disk;
        let entries = if let Some(entries) = self.regions.get(&r) {
            entries
        } else {
            let read = match self.gens {
                Some(_) => self.gen_region_bytes(r).and_then(|b| {
                    b.ok_or_else(|| SaveError::Io(std::io::ErrorKind::NotFound.into()))
                }),
                None => fs::read(self.dir.join(region::file_name(r))).map_err(Into::into),
            };
            match read {
                Ok(bytes) => {
                    disk = region::decode(&bytes)?;
                    if disk.keys().any(|p| region::region_of(*p) != r) {
                        return Err(SaveError::Corrupt("区块与区域文件不符".into()));
                    }
                }
                Err(SaveError::Io(e)) if e.kind() == std::io::ErrorKind::NotFound => {
                    return Ok(None)
                }
                Err(e) => return Err(e),
            }
            &disk
        };
        entries
            .get(&pos)
            .map(|b| decode_chunk(b, &self.remap))
            .transpose()
    }

    /// 另存已落盘地形，沿用名称表、未访问区块及已停用的状态域。启用域由宿主随后写回。
    pub fn fork_terrain(
        &self,
        dir: impl Into<PathBuf>,
        registry: &dyn BlockRegistry,
    ) -> Result<Self, SaveError> {
        if !self.dirty.is_empty() {
            return Err(SaveError::Corrupt("另存前需要先写回修改过的区块".into()));
        }
        let mut out = Self::new(dir.into(), registry, self.meta.clone());
        let created = !out.dir.try_exists()?;
        if !created && out.dir.join("world.txt").try_exists()? {
            return Err(SaveError::Corrupt("目录里已有存档".into()));
        }
        if created {
            fs::create_dir_all(&out.dir)?;
        }
        let copied = if self.gens.is_some() {
            self.fork_generational(&mut out)
        } else {
            self.copy_terrain(&out)
        };
        if let Err(e) = copied {
            if created {
                let _ = fs::remove_dir_all(&out.dir);
            }
            return Err(e);
        }
        Ok(out)
    }

    fn copy_terrain(&self, out: &Self) -> Result<(), SaveError> {
        for file in fs::read_dir(&self.dir)? {
            let file = file?;
            let name = file.file_name();
            let Some(n) = name.to_str().filter(|s| {
                (s.starts_with("r.") && s.ends_with(".mwr"))
                    || (s.starts_with("state.") && s.ends_with(".mws"))
            }) else {
                continue;
            };
            let dst = out.dir.join(n);
            if !file.file_type()?.is_file() || dst.try_exists()? {
                return Err(SaveError::Corrupt(format!("区域文件无法另存 {n}")));
            }
            let bytes = fs::read(file.path())?;
            if n.starts_with("state.") {
                crate::state::decode(&bytes)?;
            } else {
                let entries = region::decode(&bytes)?;
                for pos in entries.keys() {
                    if region::file_name(region::region_of(*pos)) != n {
                        return Err(SaveError::Corrupt(format!("区块与区域文件不符 {n}")));
                    }
                }
            }
            write_atomic(&dst, &bytes)?;
        }
        write_atomic(&out.dir.join("world.txt"), out.meta.to_text().as_bytes())?;
        Ok(())
    }

    /// 存档目录。
    pub(crate) fn dir(&self) -> &Path {
        &self.dir
    }

    pub(crate) fn note_problem(&mut self, text: String) {
        self.problems.push(text);
    }

    pub fn meta(&self) -> &WorldMeta {
        &self.meta
    }

    /// 存档里有、当前注册表里没有的方块名称。这些格子读成空气。
    pub fn missing_blocks(&self) -> &[String] {
        self.remap.missing()
    }

    pub fn cached_regions(&self) -> usize {
        self.regions.len()
    }

    /// 读档时遇到的损坏文件等问题，供界面提示。损坏的区域文件改名为 `.corrupt` 留存。
    pub fn problems(&self) -> &[String] {
        &self.problems
    }

    /// 改写元数据（出生点、记录）并立即落盘。
    pub fn update_meta(&mut self, f: impl FnOnce(&mut WorldMeta)) -> Result<(), SaveError> {
        f(&mut self.meta);
        self.persist_meta()
    }

    pub(crate) fn persist_meta(&mut self) -> Result<(), SaveError> {
        let text = self.meta.to_text();
        if self.gens.is_some() {
            self.meta_disk = Some(text);
            return self.gen_meta_changed();
        }
        write_atomic(&self.dir.join("world.txt"), text.as_bytes())?;
        self.meta_disk = Some(text);
        Ok(())
    }

    pub(crate) fn ensure_region(&mut self, r: RegionPos) -> Result<&mut Entries, SaveError> {
        match self.regions.entry(r) {
            Entry::Occupied(e) => Ok(e.into_mut()),
            Entry::Vacant(slot) if self.gens.is_some() => {
                let bytes = self
                    .gens
                    .as_ref()
                    .map(|g| g.store.read_region(r))
                    .transpose()?
                    .flatten();
                let mut entries = match bytes.map(|b| region::decode(&b)) {
                    Some(Ok(e)) => e,
                    Some(Err(e)) => {
                        self.problems.push(format!("{}：{e}", region::file_name(r)));
                        Entries::new()
                    }
                    None => Entries::new(),
                };
                if let Some(staged) = self.staged.remove(&r) {
                    entries.extend(staged);
                }
                Ok(slot.insert(entries))
            }
            Entry::Vacant(slot) => {
                let path = self.dir.join(region::file_name(r));
                let mut entries = match fs::read(&path) {
                    Ok(bytes) => region::decode(&bytes).unwrap_or_else(|e| {
                        self.problems.push(format!("{}：{e}", region::file_name(r)));
                        let _ = fs::rename(&path, path.with_extension("corrupt"));
                        Entries::new()
                    }),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Entries::new(),
                    Err(e) => return Err(e.into()),
                };
                if let Some(staged) = self.staged.remove(&r) {
                    entries.extend(staged);
                }
                Ok(slot.insert(entries))
            }
        }
    }
}
