//! 废城探险的接线模块：安全站登记台、泵站控制台、维修间物资柜三种站点。
//!
//! 规则在 `mw-expedition`。站点不碰世界：点灯、开闸都走
//! [`mw_runtime::sites::world_link`] 的“请求—答复”，由宿主执行。
//! 时间只来自宿主推进的游戏毫秒，停服期间不补算。
//!
//! 站点命令：`store 物品 件数`（交料）、`unload 物品 件数`（物资柜出货）、
//! `world …` 与 `done …`（宿主的世界答复）。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod codec;
mod depot;
mod locker;
mod pump;

pub use depot::{Depot, DepotView, DEPOT_ID};
pub use locker::{Locker, LockerView, LOCKER_ID};
pub use pump::{Pump, PumpState, PumpView, PUMP_ID};

use mw_runtime::sites::{SiteViews, Sites};
use mw_runtime::{BuildError, Builder, Module};

/// 废城地图包清单。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "expedition",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["expedition"],
    domains: &["base:exp_depot", "base:exp_locker", "base:exp_pump"],
};

/// 登记台快照。
pub type DepotSnapshot = SiteViews<DepotView>;
/// 泵站快照。
pub type PumpSnapshot = SiteViews<PumpView>;
/// 物资柜快照。
pub type LockerSnapshot = SiteViews<LockerView>;

macro_rules! site_module {
    ($name:ident, $site:ty, $id:expr, $doc:literal) => {
        #[doc = $doc]
        pub struct $name;

        impl Module for $name {
            fn id(&self) -> &'static str {
                $id
            }
            fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
                let reg = b.registry();
                reg.kind("block");
                reg.ids("block", [$id.to_owned()])?;
                b.system(Sites::<$site>::new(b.seed()))
            }
        }
    };
}

site_module!(DepotModule, Depot, DEPOT_ID, "安全站登记台模块。");
site_module!(PumpModule, Pump, PUMP_ID, "泵站控制台模块。");
site_module!(LockerModule, Locker, LOCKER_ID, "维修间物资柜模块。");
