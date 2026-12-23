//! 港口的接线模块：在世界里认出码头调度台和岸桥，配成航线。
//!
//! - 航线规则（装卸、开船、压港）归 `mw-sea-lane`，这里只管哪座码头有几台岸桥、和谁通航；
//! - 岸桥归最近的调度台管，[`REACH`] 格以内才算，伸出去的大梁下面要有水，船就靠在那里；
//! - 两座调度台设成同一个航线号就通航，第三座同号的排队等着；
//! - 货经 [`DockIo`] 进出，电由宿主按 [`SeaportSite::demands`] 结算后用 [`SeaportSite::set_power`] 告知；
//! - 见过的调度台和岸桥写进存档，区块没载入时船照样跑。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod berth;
mod events;
mod save;
mod site;
mod view;

pub use berth::{Berth, BERTH_OUT};
pub use mw_sea_lane::{Stock, Voyage};
pub use site::{DockIo, SeaportSite, CRANE_POWER, DESK_POWER, MAX_ROUTE, REACH};
pub use view::{DockStall, DockView};

/// 玩法包静态清单。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "seaport",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["seaport"],
    domains: &["workshop_seaport"],
};
