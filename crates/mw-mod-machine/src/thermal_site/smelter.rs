//! 冶炼控制器成形后的炉子参数：档位、工位与暂定功率映射到 `mw-machine` 的动态炉温。
//!
//! 升温每秒 100 度、降温每秒 50 度、保温为加热功率的四分之一、超温每 500 度缩短一成
//! （最多三成）都由 `mw_machine::Furnace` 固定实现，与分片 `industry-structures-1` 的
//! 控制器字段一致，这里不重复。功率与工时是暂定值，集中在 `mw_content::shard_items::smelter_balance`。
use super::Heater;
use mw_content::shard_items::smelter_balance as bal;
use mw_machine::{Furnace, FurnaceRecipe, FurnaceSpec};
use mw_power::Port;
use mw_structure::industry_structures_1::chamber_stations;
use mw_structure::PortKind;
use mw_world::{BlockId, BlockPos, BlockRegistry};
use std::collections::BTreeMap;

/// 炉端口在电网里的优先序号，与窑体一致。
const PORT_SEQ: u32 = 2;

/// 登记表里的冶炼控制器与能量口方块，按档位索引。
pub(super) struct SmelterBlocks {
    controllers: BTreeMap<BlockId, u8>,
    ports: BTreeMap<BlockId, u8>,
}

impl SmelterBlocks {
    pub(super) fn new(blocks: &dyn BlockRegistry) -> Self {
        let find = |prefix: &str, tiers: std::ops::RangeInclusive<u8>| {
            tiers
                .filter_map(|t| Some((blocks.lookup(&format!("{prefix}_t{t}"))?, t)))
                .collect()
        };
        Self {
            controllers: find("base:smelter_controller", 1..=bal::MAX_TIER),
            ports: find("base:port_energy", 1..=7),
        }
    }

    pub(super) fn controller_tier(&self, block: BlockId) -> Option<u8> {
        self.controllers.get(&block).copied()
    }

    pub(super) fn is_controller(&self, block: BlockId) -> bool {
        self.controllers.contains_key(&block)
    }

    pub(super) fn port_tier(&self, block: BlockId) -> Option<u8> {
        self.ports.get(&block).copied()
    }
}

/// 第 `tier` 档、`stations` 个工位的炉参数。
pub(super) fn spec(tier: u8, stations: usize) -> FurnaceSpec {
    FurnaceSpec {
        port: Port {
            node: 0,
            tier,
            width: 1,
            seq: PORT_SEQ,
        },
        heat_power: bal::heat_power(tier),
        stations,
        brick_every: bal::BATCHES_PER_BRICK,
    }
}

/// 第 `tier` 档的炉配方：最低炉温、工时与每个工位的运行功率。
pub(super) fn recipe(tier: u8) -> FurnaceRecipe {
    FurnaceRecipe {
        temp_deg: bal::RECIPE_DEG,
        duration_ms: bal::BATCH_MS,
        power: bal::run_power(tier),
    }
}

/// 由加热功率反推档位；存档只记功率，不是本表里的值就是无效炉。
pub(super) fn tier_of_heat_power(heat_power: u64) -> Option<u8> {
    (1..=bal::MAX_TIER).find(|&t| bal::heat_power(t) == heat_power)
}

/// 存档里的炉参数是否是某一档冶炼炉：配方、炉衬批数与工位数（1 至 3）都要对得上。
pub(super) fn valid_saved(spec_: &FurnaceSpec, recipe_: &FurnaceRecipe) -> Option<u8> {
    let tier = tier_of_heat_power(spec_.heat_power)?;
    let ok = (1..=3).contains(&spec_.stations)
        && spec_.brick_every == bal::BATCHES_PER_BRICK
        && *recipe_ == recipe(tier);
    ok.then_some(tier)
}

/// 成形结构里的取电点与参数：第一个能量口作端子，供电档位取控制器与能量口中较低者，
/// 工位数按炉膛节数算。没有能量口时返回 `None`。
pub(super) fn wiring(
    controller_tier: u8,
    segments: u32,
    ports: &[(BlockPos, PortKind)],
    port_tier_at: impl Fn(BlockPos) -> Option<u8>,
) -> Option<(BlockPos, u8, usize)> {
    let (pos, _) = ports.iter().find(|(_, k)| *k == PortKind::Power)?;
    let tier = controller_tier.min(port_tier_at(*pos)?);
    let stations = chamber_stations(segments).unwrap_or(1) as usize;
    Some((*pos, tier, stations))
}

impl Heater {
    /// 结构成形后按供电档位与工位数换成对应的炉；参数没变就原样保留。
    /// 换炉只带走炉衬库存，运行中的批次与订单不带，因为工位数变了批次无处安放。
    pub(super) fn fit(&mut self, tier: u8, stations: usize, port: BlockPos) -> BlockPos {
        let (want, want_recipe) = (spec(tier, stations), recipe(tier));
        if self.spec != want || self.recipe != want_recipe {
            let mut furnace = Furnace::new(want, want_recipe);
            furnace.add_bricks(self.furnace.bricks());
            self.furnace = furnace;
            self.io.reset_furnace();
            self.spec = want;
            self.recipe = want_recipe;
        }
        port
    }
}
