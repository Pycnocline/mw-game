//! 储能柜、抽水蓄能电站、输电线缆与电力仪表接线模块。
//!
//! 未登记线路时设备直连，登记后共享并联总容量，按柜号再按电站号分配。
//! 仅依赖 `mw-runtime` 与 `mw-gridstore`，不直接依赖 `mw-save` 或其他 `mw-mod-*` 模块；
//! 托管储能柜充放限流、抽水蓄能充放与水头变化、输电线缆压限、`Meter` 读数、`GridStoreDispatched` 事件发布、只读快照与二进制持久化。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod codec;
mod commands;
mod model;
mod system;

use mw_runtime::{BuildError, Builder, Module};

pub use model::{CabinetView, GridStoreDispatched, GridStoreSnapshot, StationView};
pub use mw_gridstore::HeadPolicy;
pub use system::GridStoreSystem;

/// 储能、抽水蓄能与输电模块共用的稳定标识。
pub const GRIDSTORE_ID: &str = "base:gridstore";

/// 将储能柜、抽水蓄能、输电容量与电网仪表接入世界底座的模块。
#[derive(Clone, Copy, Debug, Default)]
pub struct GridStoreModule;

impl Module for GridStoreModule {
    fn id(&self) -> &'static str {
        GRIDSTORE_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids(
            "block",
            [
                "base:battery_t2",
                "base:battery_t3",
                "base:pumped_station_controller_t2",
                "base:pump_unit_t2",
                "base:turbine_unit_t2",
                "base:grid_meter",
            ]
            .map(str::to_owned),
        )?;
        b.system(GridStoreSystem::empty())
    }
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "gridstore",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["gridstore"],
    domains: &[GRIDSTORE_ID],
};
