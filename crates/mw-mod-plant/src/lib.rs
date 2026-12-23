//! 巨型工厂厂房的接线模块：在世界里认出厂房终端，成形后按游戏时间运转整厂。
//!
//! - 哪个方块是墙、门、过滤单元、终端、设备与出入口，由宿主给出的 [`Catalog`] 决定；
//! - 成形检测用 `mw-enclosure`，条件与洁净度用 `mw-plant-hall`，聚合生产用 `mw-plant-line`；
//! - 出入口的实物经 [`HallIo`] 搬运，电力由宿主按 [`PlantSite::demand`] 结算后传入；
//! - 只依赖游戏时间：固定 50 毫秒一刻推进；存档按终端位置记内部游程与边界摘要，
//!   载入时核对摘要，不重新洪泛。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod aisle;
mod catalog;
mod crew;
mod factory;
mod hall;
mod haul;
mod rank;
mod running;
mod save;
mod shelter;
mod site;
mod stall;
mod survey;
mod switch;
mod view;

pub use catalog::{Catalog, DeviceSpec, Part};
pub use crew::Crew;
pub use factory::PlantFactory;
pub use haul::Trip;
pub use mw_plant_hall::{Capability, Missing};
pub use mw_plant_line::Res;
pub use mw_plant_parts::{Module, Span, STATIONS_PER_MODULE};
pub use site::{PlantSite, CELLS_PER_TICK};
pub use view::{HallIo, HallView, PieceView, PortKind, Stall};

/// 玩法包静态清单。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "plant",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["plant"],
    domains: &["workshop_plant_halls"],
};
