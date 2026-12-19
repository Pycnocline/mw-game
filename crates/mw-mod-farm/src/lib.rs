//! 田地、相邻杂交、温室和野生植物。露天格子按 16 列行优先排列，编号从 0 开始。
//!
//! `plant 格 作物名 [基质]`、`harvest 格`、`cross 格`、`feed 格`、`weather 温 湿 浇水开关`。
//! `greenhouse 槽 作物名 株数 [基质]`、`supply 肥料 微桶水`、`shift 温差 湿差`。
//! `wild berry|fiber` 采集对应再生点，`take 物品名 数量` 从收获仓取走物品。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]
mod command;
mod field;
mod persist;
mod system;

pub use field::CropView;
use mw_crops::{CropTable, GhStock, Greenhouse, RegenSpot};
use mw_genome::Climate;
use mw_runtime::{BuildError, Builder, Module};
use std::{collections::BTreeMap, sync::Arc};
pub use system::{FarmSnapshot, FarmSystem, Harvest};

/// 农田与温室的系统、模块和存档标识。
pub const FARM_ID: &str = "base:farm";
/// 一片田地和共用气候的八槽温室。
pub struct FarmModule;
impl FarmModule {
    /// 加载种植表。世界种子决定同一格、同一时刻的杂交结果。
    pub fn system(seed: u64) -> Result<FarmSystem, BuildError> {
        let crops = CropTable::from_json(include_str!("../data/crops.json"))
            .map_err(BuildError::Invalid)?;
        Ok(FarmSystem {
            seed,
            crops: Arc::new(crops),
            plots: BTreeMap::new(),
            sticks: BTreeMap::new(),
            climate: Climate { temp: 2, humid: 1 },
            watered: true,
            house: Greenhouse::new(3),
            stock: GhStock::default(),
            slots: BTreeMap::new(),
            spots: [RegenSpot::default(); 2],
            outputs: BTreeMap::new(),
            now: 0,
        })
    }
}
impl Module for FarmModule {
    fn id(&self) -> &'static str {
        FARM_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let system = Self::system(b.seed())?;
        let reg = b.registry();
        reg.kind("block");
        reg.kind("item");
        reg.ids("item", ["base:fiber".into()])?;
        reg.ids(
            "block",
            system
                .crops
                .defs
                .iter()
                .map(|c| format!("base:crop_{}", c.id)),
        )?;
        reg.ids(
            "item",
            system
                .crops
                .defs
                .iter()
                .map(|c| format!("base:seed_{}", c.id)),
        )?;
        reg.ids(
            "item",
            system
                .crops
                .defs
                .iter()
                .filter(|c| c.substrate.is_none())
                .map(|c| c.produce.clone()),
        )?;
        reg.ids(
            "block",
            [
                "base:greenhouse_t3",
                "base:wild_berry_bush",
                "base:wild_fiber_grass",
                "base:crop_stick_double",
            ]
            .map(String::from),
        )?;
        b.system(system)
    }
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "farm",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["farm"],
    domains: &[FARM_ID],
};
