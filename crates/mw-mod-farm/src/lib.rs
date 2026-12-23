//! 田地、相邻杂交、温室和野生植物。露天格子按 16 列行优先排列，编号从 0 开始。
//!
//! “格”是旧版槽号或 `x,y,z` 坐标；接入 [`FarmSite`] 后按位置取气候、灌溉与降雨。
//! `till 格`、`untill 格`、`clear 格` 开垦、撤销耕地与清除作物（保留土壤）。
//! `plant 格 作物名 [基质]`、`harvest 格`、`cross 格`、`feed 格`、`weather 温 湿 浇水开关`。
//! `greenhouse 槽 作物名 株数 [基质]`、`supply 肥料 微桶水`、`shift 温差 湿差`、
//! `controller 3|4` 换温室控制器（3 档 8 槽、4 档 32 槽；只在温室为空时可换，换后气候平移与养分池清零）。
//! `wild berry|fiber` 采集对应再生点，`take 物品名 数量` 从收获仓取走物品。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]
mod command;
mod coords;
mod device_kind;
mod device_stock;
mod devices;
mod embed;
mod field;
mod greenhouse_station;
pub mod host;
mod manager;
mod modules;
mod persist;
mod seedbank;
mod site;
mod system;

pub use devices::{
    FarmDevice, FarmDeviceSnapshot, FarmDeviceView, FarmDevicesModule, DEVICE_BLOCKS,
    DEVICE_PROBES, FARM_DEVICES_ID,
};
pub use embed::CellView;
pub use field::CropView;
pub use greenhouse_station::{
    GreenhouseSnapshot, GreenhouseStationModule, GreenhouseView, GREENHOUSE_BLOCKS,
    GREENHOUSE_STATION_ID,
};
pub use manager::{
    zone_choices, FarmManager, FarmManagerModule, FarmManagerSnapshot, FarmManagerView, Zone,
    FARM_MANAGER_ID, FRAME_BLOCK, MANAGER_BLOCK,
};
pub use modules::GhModules;
use mw_crops::{CropTable, GhStock, Greenhouse, RegenSpot};
use mw_genome::Climate;
use mw_runtime::{BuildError, Builder, Module};
pub use site::{FarmSite, Pos};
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
        Ok(Self::system_with(seed, crops))
    }
    /// 用宿主自己的种植表构造。单机内置的小麦用此入口，成长节奏不随默认表变化。
    pub fn system_with(seed: u64, crops: CropTable) -> FarmSystem {
        FarmSystem {
            seed,
            crops: Arc::new(crops),
            plots: BTreeMap::new(),
            sticks: BTreeMap::new(),
            tilled: BTreeMap::new(),
            site: None,
            climate: Climate { temp: 2, humid: 1 },
            watered: true,
            house: Greenhouse::new(3),
            stock: GhStock::default(),
            slots: BTreeMap::new(),
            spots: [RegenSpot::default(); 2],
            outputs: BTreeMap::new(),
            seeds: BTreeMap::new(),
            gh_modules: GhModules::default(),
            now: 0,
        }
    }
}
impl Module for FarmModule {
    fn id(&self) -> &'static str {
        FARM_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let system = Self::system(b.seed())?;
        register(b, system)
    }
}
/// 接入宿主现场的农田模块：按位置取气候，灌溉与降雨经 [`FarmSite`] 输入。
pub struct FarmHosted(pub Arc<dyn FarmSite>);
impl Module for FarmHosted {
    fn id(&self) -> &'static str {
        FARM_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let system = FarmModule::system(b.seed())?.with_site(self.0.clone());
        register(b, system)
    }
}
fn register(b: &mut Builder, system: FarmSystem) -> Result<(), BuildError> {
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
