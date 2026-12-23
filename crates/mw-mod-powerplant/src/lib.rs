//! 大型多方块发电设备的接线模块：大型焚烧炉、大型汽轮机、裂变堆芯、富集燃料堆、等离子涡轮、聚变环，
//! 以及厂房尺寸的池式大堆芯与整机汽轮机组。
//!
//! 设备的结构由 `mw-structure` 的 [`mw_structure::power_plants`] 蓝图识别，成形后这里负责运转：
//!
//! - 口是普通工场机器，管线像接机器一样接它们；设备只持弱句柄，口被拆走后读写都当作没有；
//! - 每个能量口在电网里登记成一个发电源（`mw_machine::Factory::set_site_terminals_for`，所有者名 `powerplant`），
//!   供电档位取控制器与能量口中较低者，口数乘单口额定功率就是输出上限；
//! - 设备只依赖游戏时间：电网每次求解前按流逝的毫秒推进，同样的输入在不同更新频率下得到同样的状态；
//! - 存档按控制器位置记设备状态与发电缓冲，区块晚到也能接手。
//!
//! 本模块只依赖底座与规则库：`mw-machine`、`mw-power`、`mw-structure`、`mw-world`，
//! 以及各设备的规则库 `mw-reactor`、`mw-thermal`。不引用其他接线模块，也不引用宿主。
//! 宿主（`mw-factory-host`）把结构识别的结果以闭包交给 [`PowerPlantSite::apply`]。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod appearance;
mod balance;
mod basin;
mod boiler;
mod client;
mod device;
mod dry_store;
mod enriched;
mod fission;
mod fusion;
mod grand_turbine;
mod incinerator;
mod intake;
mod kind;
mod parts;
mod patches;
mod piston;
mod plasma;
mod pool;
mod port_blocks;
mod ports;
mod queries;
mod save;
mod screens;
mod site;
mod spectacle;
mod station;
mod status;
mod turbine;
mod well;

pub use boiler::BrickBoiler;
pub use client::BUFFER_SECONDS;
pub use device::{Device, Ids, Run, Supply, BEAT_MS, FLUID_KEYS, ITEM_KEYS};
pub use enriched::EnrichedReactor;
pub use fission::FissionCore;
pub use fusion::FusionRing;
pub use grand_turbine::GrandTurbine;
pub use incinerator::Incinerator;
pub use kind::{port_rating, Kind, ALL as KINDS};
pub use mw_structure::power_plants::{PlantPart, PLANT_PARTS};
pub use parts::{Gauge, PartView};
pub use piston::Piston;
pub use plasma::PlasmaTurbine;
pub use pool::{PoolCore, FULL_STEAM_ML_S};
pub use port_blocks::PortBlocks;
pub use ports::{Ports, Role};
pub use screens::SCREEN_BLOCK;
pub use site::PowerPlantSite;
pub use spectacle::PLUME_BLOCK;
pub use station::{StationKind, StationReactor, StationView, CONSOLE_BLOCK, STATION_RADIUS};
pub use status::{PlantStatus, Stall};
pub use turbine::SteamTurbine;

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "powerplant",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["powerplant"],
    domains: &["workshop_powerplants"],
};
