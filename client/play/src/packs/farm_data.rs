//! 农耕玩法包的常量、作物表、物品/配方声明与气候/灌溉采样辅助。

use mw_genome::Climate;
use mw_world::{
    BlockId, BlockPos, BlockRegistry, ChunkPos, Registry, World, WorldEvent, CHUNK_SIZE,
};
use mw_worldgen::climate::{ClimateSource, LatticeClimate};
use std::collections::{BTreeMap, BTreeSet};

/// 农耕玩法包的稳定唯一标识。
pub const FARM_PACK_ID: &str = "base:pack_farm";
/// 存档中保存农田与作物状态的域名称。
pub const FARM_PLOTS_DOMAIN: &str = "farm_plots";
/// 耕地方块名称。
pub const FARMLAND_BLOCK: &str = "base:farmland";
/// 小麦 1~4 阶段生长方块名称。
pub const CROP_STAGE_BLOCKS: [&str; 4] = [
    "base:crop_wheat_s1",
    "base:crop_wheat_s2",
    "base:crop_wheat_s3",
    "base:crop_wheat_s4",
];
/// 小麦种子物品键名。
pub const SEED_WHEAT: &str = "seed_wheat";
/// 小麦收获物物品键名。
pub const PRODUCE_WHEAT: &str = "produce_wheat";
/// 木锄物品键名。
pub const WOODEN_HOE: &str = "wooden_hoe";

pub(crate) const WATER_RADIUS: i32 = 4;

pub(crate) const WHEAT_CROP_JSON: &str = r#"{
  "crops": [
    {
      "id": "wheat",
      "temp": 2,
      "temp_tol": 2,
      "humid": 1,
      "humid_tol": 1,
      "stages": 4,
      "stage_ms": 10000,
      "rate_milli": 2000,
      "produce": "produce_wheat"
    }
  ]
}"#;

pub(crate) const FARM_ITEMS_JSON: &str = r#"{
  "items": [
    {"key": "seed_wheat", "name": "小麦种子", "category": "material", "max_stack": 64, "color": 11579472},
    {"key": "produce_wheat", "name": "小麦", "category": "material", "max_stack": 64, "color": 14467160},
    {"key": "wooden_hoe", "name": "木锄", "category": "tool", "max_stack": 1, "color": 10516544, "durability": 60}
  ]
}"#;

pub(crate) const FARM_RECIPES_JSON: &str = r#"{
  "recipes": [
    {
      "id": "wooden_hoe",
      "station": "workbench",
      "shape": ["PP", " S", " S"],
      "key": {"P": "plank", "S": "stick"},
      "output": {"item": "wooden_hoe", "count": 1}
    },
    {
      "id": "seed_wheat_from_wheat",
      "station": "hand",
      "shapeless": ["produce_wheat"],
      "output": {"item": "seed_wheat", "count": 2}
    }
  ]
}"#;

/// 将世界生成格网气候映射为 `mw_genome::Climate`（温度 0..=4，湿度 0..=2）。
pub(crate) fn climate_at(seed: i64, pos: BlockPos) -> Climate {
    let lattice = LatticeClimate::default();
    let (temp_tier, humid_tier) = lattice.tiers(seed, i64::from(pos.x), i64::from(pos.z));
    let temp = temp_tier.min(4) as u8;
    let humid = match humid_tier {
        0 | 1 => 0,
        2 => 1,
        _ => 2,
    };
    Climate { temp, humid }
}

fn is_water(registry: &Registry, block: BlockId) -> bool {
    registry
        .def(block)
        .is_some_and(|def| def.liquid && !def.name.contains("lava"))
}

// 灌溉范围为 9 × 3 × 9，任一轴最多跨两个相邻区块。
// 用区块坐标的奇偶组合索引每块的水源数，每项至多 243。
pub(crate) type Water = [u8; 8];
pub(crate) const DRY: Water = [0; 8];
pub(crate) type WaterChanges = BTreeMap<BlockPos, (bool, bool)>;

/// 已加载块可直接取最终样本。已卸载块只保留每个变化坐标的首次旧值和最后新值。
pub(crate) fn water_changes(
    world: &World,
    registry: &Registry,
    events: &[WorldEvent],
    dirty: &mut BTreeSet<ChunkPos>,
) -> WaterChanges {
    let mut changes = WaterChanges::new();
    for event in events {
        match *event {
            WorldEvent::ChunkLoaded(chunk) => {
                dirty.insert(chunk);
            }
            WorldEvent::BlockChanged { pos, old, new } => {
                let (before, after) = (is_water(registry, old), is_water(registry, new));
                if before == after {
                    continue;
                }
                dirty.insert(pos.chunk());
                if world.chunk(pos.chunk()).is_none() {
                    changes.entry(pos).or_insert((before, after)).1 = after;
                }
            }
            WorldEvent::ChunkUnloaded(_) => {}
        }
    }
    changes
}

fn bounds(pos: BlockPos) -> (BlockPos, BlockPos) {
    (
        BlockPos::new(
            pos.x.saturating_sub(WATER_RADIUS),
            pos.y.saturating_sub(1),
            pos.z.saturating_sub(WATER_RADIUS),
        ),
        BlockPos::new(
            pos.x.saturating_add(WATER_RADIUS),
            pos.y.saturating_add(1),
            pos.z.saturating_add(WATER_RADIUS),
        ),
    )
}

fn neighbors(near: BlockPos, far: BlockPos) -> impl Iterator<Item = ChunkPos> {
    let (a, b) = (near.chunk(), far.chunk());
    (a.x..=b.x).flat_map(move |x| {
        (a.y..=b.y).flat_map(move |y| (a.z..=b.z).map(move |z| ChunkPos::new(x, y, z)))
    })
}

pub(crate) fn source_changed(pos: BlockPos, dirty: &BTreeSet<ChunkPos>) -> bool {
    let (near, far) = bounds(pos);
    !dirty.is_empty() && neighbors(near, far).any(|chunk| dirty.contains(&chunk))
}

fn for_each_region(pos: BlockPos, mut visit: impl FnMut(ChunkPos, usize, BlockPos, BlockPos, u8)) {
    let (near, far) = bounds(pos);
    for chunk in neighbors(near, far) {
        let slot = ((chunk.x & 1) | ((chunk.y & 1) << 1) | ((chunk.z & 1) << 2)) as usize;
        let origin = chunk.origin();
        let end = origin.offset([CHUNK_SIZE - 1; 3]);
        let a = BlockPos::new(
            near.x.max(origin.x),
            near.y.max(origin.y),
            near.z.max(origin.z),
        );
        let b = BlockPos::new(far.x.min(end.x), far.y.min(end.y), far.z.min(end.z));
        let capacity = (b.x - a.x + 1) * (b.y - a.y + 1) * (b.z - a.z + 1);
        visit(chunk, slot, a, b, capacity as u8);
    }
}

pub(crate) fn valid_water(pos: BlockPos, water: Water) -> bool {
    let mut limits = DRY;
    for_each_region(pos, |_, slot, _, _, capacity| limits[slot] = capacity);
    water.into_iter().zip(limits).all(|(n, limit)| n <= limit)
}

/// 只访问灌溉范围内的坐标。缺失块按本批编辑的净差修正，不能把卸载视为移水。
pub(crate) fn sample_water(
    world: &World,
    registry: &Registry,
    pos: BlockPos,
    mut water: Water,
    changes: &WaterChanges,
) -> Water {
    for_each_region(pos, |chunk, slot, a, b, capacity| {
        let loaded = world.chunk(chunk);
        if loaded.is_none() && changes.is_empty() {
            return;
        }
        let mut count = if loaded.is_some() {
            0
        } else {
            i16::from(water[slot])
        };
        for y in a.y..=b.y {
            for z in a.z..=b.z {
                for x in a.x..=b.x {
                    let p = BlockPos::new(x, y, z);
                    if let Some(data) = loaded {
                        count += i16::from(is_water(registry, data.get(p.local())));
                    } else if let Some(&(before, after)) = changes.get(&p) {
                        count += i16::from(after) - i16::from(before);
                    }
                }
            }
        }
        water[slot] = count.clamp(0, i16::from(capacity)) as u8;
    });
    water
}
