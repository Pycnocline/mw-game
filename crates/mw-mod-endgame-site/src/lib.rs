//! 终局设备的站点接线模块：目前接微粒收集器，放下方块即入网，按游戏时间产出星际微粒。
//!
//! 规则在 `mw-endgame` 的 `archive::Collector`，电网适配在 `mw-endgame-grid` 的 [`CollectorUnit`]，
//! 本模块只管它们在世界里的落点：
//!
//! - 收集器方块（`base:particle_collector`）同时是一台没有配方的单格机器（输出缓冲 64 份，
//!   管线与窗口照常用）和一个电网端子：端子是零容量的储能锚点（与大型发电设备的负载口一样），
//!   所以收集器在电网里是一个五档负载，每个收集单元每秒 20 单位（占位值，见 [`UNIT_POWER`]）；
//! - 一格方块一个收集单元：每 300 秒一份微粒，满额拿到电才走进度，断电进度暂停保留；
//! - 产出先记在单元里，由宿主在每次推进之后用 [`EndgameSite::drain`] 搬进该格机器的输出缓冲，
//!   缓冲满了余下的留在单元里，单元里攒到 [`HOLD_MAX`] 份就不再申请电，等取走后接着走；
//! - 存档按方块位置记单元状态（域 `workshop_endgame_site`），区块晚到也能接手；
//!   存档字节先推进到存档时刻，事件之间的进度不丢；
//! - 只依赖游戏时间，不读时钟。
//!
//! 只依赖底座与规则库：`mw-machine`、`mw-power`、`mw-world`、`mw-endgame-grid`，不引用宿主与别的接线模块。
//! 分层储能塔（`TowerSite`）与解析炉、催化熔炉尚未接线，见 ARCHITECTURE.md。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod client;
mod save;
mod site;

pub use client::HOLD_MAX;
pub use site::{EndgameSite, COLLECTOR_BLOCK, UNIT_POWER};

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "endgame_site",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["endgame_site"],
    domains: &["workshop_endgame_site"],
};
