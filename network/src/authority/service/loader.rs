//! 各维度的区块来源：读存档，没有时按钉选的生成器生成。

use anyhow::{ensure, Context, Result};
use mw_save::DirStore;
use mw_world::{BlockDef, BlockId, BlockRegistry, Chunk, ChunkPos, Registry, WaterTones};
use mw_worldgen::versioning::{read_pin, GeneratorCatalog, DEFAULT_PRESET};
use mw_worldgen::water_tone::chunk_water_tones;
use mw_worldgen::{decode_overrides, restore_world, Palette, SerialDispatch, WorldGen};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Mutex;

/// 仅在 `"frontier"` 预设下查询小屋宝箱的确定性战利品；默认预设返回空列表。
#[allow(dead_code)]
pub(in crate::authority) fn frontier_hut_loot(
    preset: &str,
    seed: i64,
    site_id: u64,
    chest_tag: u16,
) -> Vec<mw_sites::LootEntry> {
    if preset == mw_sites::FRONTIER_PRESET {
        mw_sites::hut_chest_loot(seed, mw_sites::SITE_VERSION, site_id, chest_tag)
    } else {
        Vec::new()
    }
}

/// 一个维度的区块来源：先读该维度存档里的区块，没有就按钉选的生成器生成。
pub(in crate::authority) struct Loader {
    dir: PathBuf,
    registry: Registry,
    /// 固定位置的宿主没有可用的生成器：存档里没有的区块就是空区块。
    generator: Option<WorldGen>,
    remap: Vec<BlockId>,
    /// 额外维度的存档命名空间；主维度为空。
    slug: Option<String>,
    seed: i64,
    tones: Mutex<ToneColumns>,
}

/// 每列区块（按横向坐标）的气候标记。与高度无关，上下叠着的区块共用一份。
type ToneColumns = HashMap<(i32, i32), Option<WaterTones>>;
/// 记满这么多列就清空重来，每列一百多字节。
const MAX_TONE_COLUMNS: usize = 4096;

impl Loader {
    pub(in crate::authority) fn open(dir: PathBuf) -> Result<Self> {
        Self::open_dim(dir, None, true)
    }

    /// 打开额外维度的区块来源：生成器版本与预设取自定义里的钉选，种子由世界种子派生，
    /// 不带主维度的地形覆盖。
    pub(in crate::authority) fn open_dim(
        dir: PathBuf,
        def: Option<&mw_worldgen::dimension::DimensionDef>,
        generate: bool,
    ) -> Result<Self> {
        let meta = mw_save::read_world_meta(&dir)?;
        crate::save_read::validate_save_metadata(&dir, &meta)?;
        let registry =
            crate::save_read::block_registry(meta.names.names().iter().map(String::as_str))?;
        let seed = match def {
            Some(d) => mw_worldgen::dimension::derive_seed(meta.seed, &d.id),
            None => meta.seed,
        };
        if !generate {
            return Ok(Self {
                dir,
                registry,
                generator: None,
                remap: Vec::new(),
                slug: def.map(|d| d.id.file_slug()),
                seed,
                tones: Mutex::default(),
            });
        }
        let mut original = Registry::new();
        let palette = Palette::register(&mut original).map_err(anyhow::Error::msg)?;
        // 小村与前沿站点用到的额外方块按名字补进生成器的编号表；缺哪种就按各自回退策略处理。
        for name in mw_hamlet::BLOCKS
            .into_iter()
            .skip(1)
            .chain(mw_sites::EXTRA_BLOCKS.iter().copied())
        {
            if original.lookup(name).is_none() && registry.lookup(name).is_some() {
                original
                    .register(BlockDef::solid(name, 1))
                    .map_err(anyhow::Error::msg)?;
            }
        }
        let hamlet_ids: BTreeMap<&str, BlockId> = mw_hamlet::BLOCKS
            .into_iter()
            .filter_map(|n| original.lookup(n).map(|id| (n, id)))
            .collect();
        let pin = match def {
            Some(d) => d.pin.clone(),
            None => read_pin(&meta.records).map_err(anyhow::Error::msg)?,
        };
        // 固定地图的方块同样不在调色板里，只在钉了这个预设时补。
        let district = pin.preset == mw_packs::expedition::EXPEDITION_PRESET;
        if district {
            for name in mw_packs::expedition::STAGE_BLOCKS {
                if original.lookup(name).is_none() {
                    original
                        .register(BlockDef::solid(name, 1))
                        .map_err(anyhow::Error::msg)?;
                }
            }
        }
        let site_ids: BTreeMap<&str, BlockId> = mw_sites::EXTRA_BLOCKS
            .iter()
            .copied()
            .filter_map(|n| original.lookup(n).map(|id| (n, id)))
            .collect();
        let mut remap = Vec::new();
        for i in 0..original.len() {
            let name = &original
                .def(BlockId(i as u32))
                .context("missing generator block")?
                .name;
            remap.push(
                registry
                    .lookup(name)
                    .with_context(|| format!("generator block unavailable: {name}"))?,
            );
        }
        let overrides = match def {
            Some(_) => Default::default(),
            None => meta
                .records
                .get("overrides")
                .map(|v| decode_overrides(v).context("invalid world overrides"))
                .transpose()?
                .unwrap_or_default(),
        };
        let mut catalog = GeneratorCatalog::new();
        let flat_palette = palette.clone();
        catalog
            .register(1, move |seed, preset| {
                match preset {
                    DEFAULT_PRESET => Ok(mw_hamlet::dress(
                        mw_ruins::dress_home(
                            restore_world(seed, palette.clone(), overrides.clone()),
                            preset,
                        ),
                        preset,
                        |n| hamlet_ids.get(n).copied(),
                    )),
                    mw_sites::FRONTIER_PRESET => Ok(mw_sites::dress_frontier(
                        restore_world(seed, palette.clone(), overrides.clone()),
                        preset,
                        |n| site_ids.get(n).copied(),
                    )),
                    // 功能试玩等单机存档钉选的超平坦预设，服务端同样能续生成。
                    mw_worldgen::FLAT_PRESET => {
                        Ok(mw_worldgen::WorldGen::flat(seed, palette.clone()))
                    }
                    mw_voyage::FAR_PRESET => mw_voyage::far_world(seed, palette.clone()),
                    mw_ruins::PLOT_PRESET => mw_ruins::plot_dim_world(seed, palette.clone()),
                    _ => mw_worldgen::Vista::from_preset(preset)
                        .map(|v| v.generator(seed, palette.clone()))
                        .ok_or_else(|| format!("unsupported preset {preset}")),
                }
            })
            .map_err(anyhow::Error::msg)?;
        let mut generator = if district {
            WorldGen::flat(seed, flat_palette)
        } else {
            catalog.create(&pin, seed).map_err(anyhow::Error::msg)?
        };
        if district {
            let stage = mw_packs::expedition::district_stage(&original);
            generator.stages.push(stage.map_err(anyhow::Error::msg)?);
        }
        Ok(Self {
            dir,
            registry,
            generator: Some(generator),
            remap,
            slug: def.map(|d| d.id.file_slug()),
            seed,
            tones: Mutex::default(),
        })
    }
    /// 这一块的水色与降水标记。一列要算 256 次气候，算过的列记着：
    /// 工作线程载入时先算好，模拟线程发布时直接取。
    pub(in crate::authority) fn tones(&self, p: ChunkPos) -> Option<WaterTones> {
        let column = (p.x, p.z);
        if let Some(known) = self.tones.lock().unwrap().get(&column) {
            return *known;
        }
        let made = chunk_water_tones(self.seed, p);
        let mut tones = self.tones.lock().unwrap();
        if tones.len() >= MAX_TONE_COLUMNS {
            tones.clear();
        }
        tones.insert(column, made);
        made
    }

    pub(in crate::authority) fn load(&self, p: ChunkPos) -> Result<Chunk> {
        self.load_in(&mut self.open_store()?, p)
    }

    /// 只读打开该维度的存档。要连续读很多区块时只开一次，再用 [`Self::load_in`]：
    /// 每次重新打开要重读区域文件，万台规模的区域一次就要两百多毫秒。
    pub(in crate::authority) fn open_store(&self) -> Result<DirStore> {
        let store = DirStore::open_readonly(&self.dir, &self.registry)?;
        ensure!(store.problems().is_empty(), "ambiguous save generation");
        Ok(store)
    }

    /// 同 [`Self::load`]，复用已打开的存档。
    pub(in crate::authority) fn load_in(&self, store: &mut DirStore, p: ChunkPos) -> Result<Chunk> {
        let saved = match &self.slug {
            Some(slug) => store.in_dimension(slug, |s| s.read_checked(p))?,
            None => store.read_checked(p)?,
        };
        if let Some(chunk) = saved {
            return Ok(chunk);
        }
        let Some(generator) = &self.generator else {
            return Ok(Chunk::default());
        };
        let mut generated = generator
            .chunks_with(&[p], &SerialDispatch)
            .pop()
            .context("no terrain result")?;
        ensure!(
            generated
                .palette()
                .iter()
                .all(|b| (b.0 as usize) < self.remap.len()),
            "unknown generator block"
        );
        // 只换调色板里的编号，不逐格重写。
        generated.remap_blocks(|b| self.remap[b.0 as usize]);
        generated.compact();
        Ok(generated)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_save::WorldMeta;
    use mw_worldgen::digest;
    use mw_worldgen::versioning::RECORD_GENERATOR_PRESET;

    fn make_save(preset: &str, seed: i64) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let mut reg = Registry::new();
        Palette::register(&mut reg).unwrap();
        for name in mw_sites::EXTRA_BLOCKS
            .iter()
            .copied()
            .chain(mw_hamlet::BLOCKS.into_iter().skip(1))
        {
            if reg.lookup(name).is_none() {
                reg.register(BlockDef::solid(name, 1)).unwrap();
            }
        }
        let mut meta = WorldMeta {
            seed,
            spawn: Some([0, 70, 0]),
            ..WorldMeta::default()
        };
        meta.records
            .insert(RECORD_GENERATOR_PRESET.into(), preset.into());
        DirStore::create(dir.path().to_path_buf(), &reg, meta).unwrap();
        dir
    }

    #[test]
    fn frontier_and_standard_stages_and_parity() {
        let std_dir = make_save(DEFAULT_PRESET, 2026);
        let std_loader = Loader::open(std_dir.path().to_path_buf()).unwrap();
        let std_names = std_loader.generator.as_ref().unwrap().stage_names();
        assert!(!std_names.contains(&"sites"));
        assert!(std_names.contains(&"hamlets"));

        let fr_dir = make_save(mw_sites::FRONTIER_PRESET, 2026);
        let fr_loader = Loader::open(fr_dir.path().to_path_buf()).unwrap();
        let fr_names = fr_loader.generator.as_ref().unwrap().stage_names();
        let spec = fr_names.iter().position(|&n| n == "specialty").unwrap();
        let sites = fr_names.iter().position(|&n| n == "sites").unwrap();
        let sup = fr_names.iter().position(|&n| n == "support").unwrap();
        assert_eq!(sites, spec + 1);
        assert_eq!(sup, sites + 1);
        assert!(!fr_names.contains(&"hamlets"));

        // 双端共享的实测站点区块（seed=2026）；锁定 standard 与 frontier 摘要以验证与单机逐位一致。
        let probe = ChunkPos::new(-62, 4, 42);
        let d_std = digest(&std_loader.load(probe).unwrap());
        let d_fr = digest(&fr_loader.load(probe).unwrap());
        assert_eq!(d_std, 0xc863_5ab0_92ef_26c1);
        assert_eq!(d_fr, 0x041f_6072_122d_511d);
        assert_ne!(d_std, d_fr);
    }
}
