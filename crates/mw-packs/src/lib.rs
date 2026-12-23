//! 玩法包的宿主无关接线：内容声明（方块、物品、配方、生物种类）与按装配计划汇总的注册表。
//!
//! 单机（`mw-play`）与独立服务端（`mw-network`）都经本包取得“有哪些包、各自带什么内容”，
//! 不再各抄一份清单。本包是编排层：依赖接线模块的宿主无关入口（`mw-mod-*::host`）与静态清单
//! （`mw-pack-host`），不含图形、窗口、网络，也不持有任何世界状态。
//! 每个包一个文件实现 [`PackContent`]，在 [`builtin`] 里登记一行，按特性开关编译。
//! 设计见 `docs/design/foundation/pack-wiring.md`。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

#[cfg(feature = "area")]
pub mod area;
#[cfg(feature = "blocks")]
mod blocks;
mod builtin;
#[cfg(feature = "blocks")]
pub mod camera;
#[cfg(feature = "combat")]
mod combat;
#[cfg(feature = "blocks")]
pub mod command_post;
#[cfg(feature = "endgame")]
mod endgame;
/// 废城探险固定地图：生成阶段与站点类型，供宿主接线。
#[cfg(feature = "blocks")]
pub mod expedition;
#[cfg(feature = "farm")]
mod farm;
mod gate;
#[cfg(feature = "husbandry")]
mod husbandry;
#[cfg(feature = "husbandry")]
pub use mw_mod_husbandry::{HusbandrySnapshot as ApiaryView, APIARY_SITES_ID};
mod intent;
#[cfg(feature = "logistics")]
mod logistics;
#[cfg(feature = "machine")]
mod machine;
#[cfg(feature = "magic")]
mod magic;
#[cfg(feature = "magic")]
mod quiet;
#[cfg(feature = "blocks")]
pub mod rack;
mod registry;
mod site_page;
mod sites;
#[cfg(feature = "magic")]
mod sites_magic;
#[cfg(feature = "structure")]
mod structure;
#[cfg(feature = "machine")]
mod usable;
#[cfg(feature = "vault")]
mod vault;
#[cfg(feature = "blocks")]
pub mod vehicle;
#[cfg(feature = "worldext")]
mod worldext;

pub use builtin::builtin;
pub use gate::{LabView, PlaceRules, TeamView};
pub use intent::{base_material_items, translate_intent, MAX_INTENT_FIELD};
#[cfg(feature = "logistics")]
pub use logistics::{register_drawer_blocks, register_frequency_chest};
#[cfg(feature = "machine")]
pub use machine::register_machine_bodies;
/// 数独、序列记忆与排查板的站点视图与目标名，宿主据此出货。
#[cfg(feature = "blocks")]
pub use mw_mod_blocks::puzzles::site::{PuzzleView, PUZZLE_ID};
#[cfg(feature = "culture")]
pub use mw_mod_culture::{CultureView, CULTURE_ID as LAB_ID};
/// 被动农区机器要看周围方块，宿主用这些登记世界读取。
#[cfg(feature = "farm")]
pub use mw_mod_farm::{
    FarmDeviceView, FarmManagerView, GreenhouseView, DEVICE_PROBES, FARM_DEVICES_ID,
    FARM_MANAGER_ID, FRAME_BLOCK, GREENHOUSE_STATION_ID,
};
#[cfg(feature = "magic")]
pub use mw_mod_magic::{
    AltarView, BrewView, DistillView, FurnaceView, GeneratorView, TableView, ALTAR_ID, BREW_ID,
    DISTILL_ID, FURNACE_ID, GENERATOR_ID, TABLE_ID,
};
/// 充谐台。
#[cfg(feature = "magic")]
pub use mw_mod_magic::{ChargerView, CHARGER_BLOCK, CHARGER_ID};
#[cfg(feature = "magic")]
pub use mw_mod_magic::{EnrichView, SewingView, ENRICH_ID, SEWING_ID};
/// `pos` 处充谐台上的刚、流、炽、蚀；那里没有充谐台为 `None`。
#[cfg(feature = "magic")]
pub fn charger_stock(sim: &mw_runtime::World, [x, y, z]: [i32; 3]) -> Option<[u32; 4]> {
    let (_, views) = sim.snapshot::<mw_runtime::sites::SiteViews<ChargerView>>()?;
    let at = mw_runtime::BlockPos::new(x, y, z);
    views.get(&at).map(|v| v.stock)
}
/// 魔法站点的出货视图，宿主用它们登记出货盘。
#[cfg(feature = "magic")]
pub use mw_mod_magic::{ArmView, CoreView, ReactorView, ARM_ID, CORE_ID, REACTOR_ID};
/// 谐质网络的工作台要从箱子取料出货，宿主用这些登记。
#[cfg(feature = "magic")]
pub use mw_mod_magic::{NetView as EssenceNetView, STORE_ID as ESSENCE_NET_ID};
/// 谐盾护符在伤害结算前吸收。
#[cfg(feature = "magic")]
pub use mw_mod_magic::{NourishCharm, ShieldCharm};
/// 仪式等划出的不刷敌怪区域。
#[cfg(feature = "magic")]
pub use quiet::quiet_zones;
pub use registry::{
    apply_pack_physics, ActorKind, BlockStage, PackContent, PackEntry, PackPhysics, PackRegistry,
};
#[cfg(feature = "machine")]
pub use site_page::endgame_page;
pub use site_page::{
    describe_site, has_site_page, parse_put, parse_take, site_action, SiteAction, SitePage,
    SiteValue,
};
#[cfg(feature = "plant")]
pub use site_page::{
    dock_page, gap_cell, lone_page, piece_page, plant_page, SWITCH_OFF, SWITCH_ON,
};
#[cfg(feature = "powerplant")]
pub use site_page::{parse_station_valve, part_page, station_page, SCRAM_ALL};
#[cfg(feature = "culture")]
pub use sites::LAB_TERMINAL_BLOCK;
#[cfg(feature = "research")]
pub use sites::RESEARCH_BOARD_BLOCK;
pub use sites::{pack_sites, PackSite, PackSites};
