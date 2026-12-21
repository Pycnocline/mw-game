//! 先统一方块名称，再把遗迹、岛和区域矿床挂到无图形的生成阶段。
use crate::late::{late_blocks, LATE, OWNED_ELSEWHERE};
use mw_oredist::{builtin_tables, ClumpStage, RegionDeposits, RegionTable, ScatterStage};
use mw_ruins::{island_worldgen, IslandBlocks, IslandStage, RuinBlocks, RuinStage};
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, Registry, AIR};
use mw_worldgen::{LateCaveStage, LateTerrainStage, Palette, WorldGen, GENERATOR_VERSION};
use std::collections::{BTreeMap, BTreeSet};

/// 旧档保留原版的生成阶段与方块编号。扩展预设有独立版本，只有新档显式启用。
pub const LEGACY: u32 = 1;
/// 区域资源表、遗迹与浮礁首次一起启用的预设。
pub const EXTENDED: u32 = 2;

const SPECIAL: &[&str] = &[
    "ruin_chest",
    "ruin_hidden_door",
    "reef_core_crystal",
    "reef_core_slag",
    "reef_core_tundra",
    "ore_reef_crystal",
    "ore_reef_slag",
    "ore_root_11",
    "clump_ore_a",
    "clump_ore_b",
    "clump_ore_c",
    "clump_ore_d",
];

/// 由固定种子构建，宿主按自己的线程预算调用单块生成。
pub struct Generators {
    legacy: WorldGen,
    regions: BTreeMap<String, WorldGen>,
    blocks: Registry,
    pub(super) extra: Vec<String>,
}

fn add_names(t: &RegionTable, names: &mut BTreeSet<String>) {
    for k in &t.kinds {
        names.insert(format!("ore_root_{}", k.root));
        names.extend(k.parts().map(|p| p.0.clone()));
    }
    if t.scatter.is_some() {
        names.insert(format!("ore_scatter_{}", t.region));
    }
}

fn register_devices(blocks: &mut Registry, structures: &[&str]) -> Result<(), String> {
    mw_machine::register_machine_blocks(blocks)?;
    mw_vault::register_vault_blocks(blocks)?;
    for &name in structures {
        blocks.register(BlockDef::solid(name, 0))?;
    }
    Ok(())
}

impl Generators {
    /// 创建全部区域的共同名称表。基础调色板的编号始终排在新增条目前。
    pub fn new(seed: i64) -> Result<Self, String> {
        Self::build(seed, None, None)
    }

    /// 桌面存档保持设备、结构、稀有矿与出生地保底编号。扩展档在已有方块表后追加设备。
    pub fn for_host(
        seed: i64,
        overrides: Option<&str>,
        structures: &[&str],
    ) -> Result<Self, String> {
        // 扩展档的设备排在额外方块之后、后期地形方块之前，旧编号不变。
        let mut gen = match overrides {
            Some(_) => Self::build(seed, Some(structures), None)?,
            None => Self::build(seed, None, Some(structures))?,
        };
        if let Some(text) = overrides {
            gen.restore_overrides(text)?;
        }
        Ok(gen)
    }

    fn build(
        seed: i64,
        desktop: Option<&[&str]>,
        devices_after: Option<&[&str]>,
    ) -> Result<Self, String> {
        if GENERATOR_VERSION != LEGACY {
            return Err("基础生成器版本变更，需明确旧档兼容策略".into());
        }
        let tables = builtin_tables().map_err(|e| e.to_string())?;
        let mut blocks = Registry::new();
        let mut palette = Palette::register(&mut blocks)?;
        if let Some(structures) = desktop {
            register_devices(&mut blocks, structures)?;
            palette = palette.with_rare_ores(mw_vault::vault_ores(&blocks)?);
        }
        let mut names: BTreeSet<String> = SPECIAL.iter().map(|s| s.to_string()).collect();
        for t in &tables {
            add_names(t, &mut names);
        }
        let mut extra = Vec::new();
        for name in names {
            let id = format!("base:{name}");
            if blocks.lookup(&id).is_none() {
                blocks.register(BlockDef::solid(&id, 0))?;
            }
            extra.push(id);
        }
        if let Some(structures) = devices_after {
            register_devices(&mut blocks, structures)?;
        }
        for name in LATE {
            let id = format!("base:{name}");
            if blocks.lookup(&id).is_none() {
                blocks.register(BlockDef::solid(&id, 0))?;
            }
            if !OWNED_ELSEWHERE.contains(name) {
                extra.push(id);
            }
        }
        let mut regions = BTreeMap::new();
        for table in tables {
            let g = region(seed, palette.clone(), &table, &blocks)?;
            regions.insert(table.region, g);
        }
        Ok(Self {
            legacy: WorldGen::standard(seed, palette),
            regions,
            blocks,
            extra,
        })
    }

    /// 载入本土的保底覆盖，其他区域沿用各自生成阶段。
    pub fn restore_overrides(&mut self, encoded: &str) -> Result<(), String> {
        let overrides = mw_worldgen::decode_overrides(encoded).ok_or("存档里的保底记录无法读取")?;
        if overrides.iter().any(|o| {
            o.specialty >= mw_worldgen::specialty::SPECIALTIES.len()
                || i32::try_from(o.x).is_err()
                || i32::try_from(o.z).is_err()
        }) {
            return Err("出生地保底记录越界".into());
        }
        self.legacy.apply_guarantee(overrides.clone());
        self.regions
            .get_mut("home")
            .ok_or("缺少本土生成器")?
            .apply_guarantee(overrides);
        Ok(())
    }

    /// 查询与生成器返回的区块对应的方块表。
    pub fn blocks(&self) -> &Registry {
        &self.blocks
    }

    /// 旧档只拥有本土，新档按内置区域名称选择生成器。
    pub fn region(&self, version: u32, name: &str) -> Option<&WorldGen> {
        match version {
            LEGACY if name == "home" => Some(&self.legacy),
            EXTENDED => self.regions.get(name),
            _ => None,
        }
    }

    /// 宿主读档后先传入已有区块，保留所有玩家修改。只有空缺的坐标才会生成。
    pub fn load_or_generate(
        &self,
        version: u32,
        name: &str,
        pos: ChunkPos,
        existing: Option<Chunk>,
    ) -> Result<Chunk, String> {
        let gen = self
            .region(version, name)
            .ok_or("区域或生成器版本不受支持")?;
        if [pos.x, pos.y, pos.z]
            .iter()
            .any(|&x| !(i32::MIN / 16..=i32::MAX / 16).contains(&x))
        {
            return Err("区块坐标越界".into());
        }
        Ok(existing.unwrap_or_else(|| gen.chunk(pos)))
    }
}

fn region(
    seed: i64,
    palette: Palette,
    t: &RegionTable,
    blocks: &Registry,
) -> Result<WorldGen, String> {
    let lookup = |name: &str| blocks.lookup(&format!("base:{name}"));
    let id = |key: &str| lookup(key).ok_or_else(|| format!("区域缺失方块 {key}"));
    if t.region == "reef" {
        let blocks = IslandBlocks {
            rock: [
                id("reef_crystal_rock")?,
                id("reef_slag_rock")?,
                id("reef_tundra_soil")?,
            ],
            soil: [
                id("reef_crystal_rock")?,
                id("reef_slag_rock")?,
                id("reef_tundra_soil")?,
            ],
            core: [
                id("reef_core_crystal")?,
                id("reef_core_slag")?,
                id("reef_core_tundra")?,
            ],
            cluster: [
                id("ore_reef_crystal")?,
                id("ore_reef_slag")?,
                id("ore_root_11")?,
            ],
            specialty: [
                id("specialty_reef_crystal")?,
                id("specialty_reef_slag")?,
                id("specialty_reef_tundra")?,
            ],
            ore: [
                id("ore_reef_crystal")?,
                id("ore_reef_slag")?,
                id("ore_root_11")?,
            ],
            outcrop: [
                Some(id("outcrop_reef_crystal")?),
                Some(id("outcrop_reef_slag")?),
                None,
            ],
        };
        return Ok(island_worldgen(
            seed,
            palette,
            IslandStage {
                cfg: Default::default(),
                blocks,
            },
        ));
    }
    let mut g = WorldGen::standard(seed, palette);
    if t.region == "belt" {
        let stage = ClumpStage::from_table(
            t,
            id("clump_crust")?,
            id("clump_rock")?,
            [
                id("clump_ore_a")?,
                id("clump_ore_b")?,
                id("clump_ore_c")?,
                id("clump_ore_d")?,
            ],
        )
        .map_err(|e| e.to_string())?;
        g.stages = vec![Box::new(stage)];
        return Ok(g);
    }
    g.deposits = Box::new(RegionDeposits::standard(t, &lookup).map_err(|e| e.to_string())?);
    g.stages
        .retain(|s| !matches!(s.name(), "scatter" | "rare-ores"));
    if t.scatter.is_some() {
        let stage = ScatterStage::from_table(t, id(&format!("ore_scatter_{}", t.region))?)
            .map_err(|e| e.to_string())?;
        g.insert_after("ores", Box::new(stage));
    }
    if t.region == "home" {
        let late = late_blocks(blocks)?;
        g.insert_after("lava", Box::new(LateCaveStage::new(late)));
        g.insert_after("cave-flora", Box::new(LateTerrainStage::new(late)));
        let blocks = RuinBlocks {
            air: AIR,
            brick: id("ruin_brick")?,
            brick_cracked: id("ruin_brick_cracked")?,
            floor: id("ruin_floor")?,
            pillar: id("ruin_pillar")?,
            stair: id("ruin_stair")?,
            chest: id("ruin_chest")?,
            marker: id("ruin_marker")?,
            doors: [
                id("ruin_door_t1")?,
                id("ruin_door_t2")?,
                id("ruin_door_t3")?,
            ],
            hidden_door: id("ruin_hidden_door")?,
            archives: [
                id("ruin_archive")?,
                id("ruin_archive_far")?,
                id("ruin_archive_deep")?,
            ],
        };
        g.stages.push(Box::new(RuinStage {
            cfg: Default::default(),
            blocks,
        }));
    }
    Ok(g)
}
