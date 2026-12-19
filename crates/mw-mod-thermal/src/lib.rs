//! 锅炉、汽轮机、燃料与可再生发电接线模块。
//!
//! 燃液与燃气机组用 generator_add 编号 liquid/gas 负载、generator_fuel 编号 燃料 数量。
//! 水轮用 river_add 编号 每格百分单位 水流格。
//! 仅依赖 `mw-runtime` 与 `mw-thermal`，不直接依赖 `mw-save` 或其他 `mw-mod-*` 模块；
//! 托管锅炉升温产汽、汽轮机耗汽发电与转子磨损、风光可再生发电积分、`ThermalGenerated` 事件发布、只读快照与二进制持久化。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod codec;
mod commands;
mod model;
mod shard;
mod system;

use mw_runtime::profile::WorldProfile;
use mw_runtime::{BuildError, Builder, Module};

pub use mw_thermal::{TurbineLimit, Wind};
pub use shard::{cluster_region, ShardedThermalSystem, ThermalShard};
pub use system::{BoilerView, ThermalGenerated, ThermalSnapshot, ThermalSystem, TurbineView};

/// 热能与可再生发电模块共用的稳定标识。
pub const THERMAL_ID: &str = "base:thermal";

/// 将锅炉、汽轮机与风光可再生发电接入世界底座的模块。
#[derive(Clone, Copy, Debug, Default)]
pub struct ThermalModule;

impl ThermalModule {
    /// 按世界配置装配热能模块；仅在测试档（`profile.sim.sharded()`）开启 `Shard` 并行。
    pub fn for_profile(profile: &WorldProfile) -> ConfiguredThermal {
        ConfiguredThermal {
            sharded: profile.sim.sharded(),
        }
    }
}

/// 按世界配置构建的热能模块。
#[derive(Clone, Copy, Debug)]
pub struct ConfiguredThermal {
    sharded: bool,
}

impl ConfiguredThermal {
    /// 当前模块是否启用了区域分片并行。
    pub fn is_sharded(&self) -> bool {
        self.sharded
    }
}

fn register_thermal(b: &mut Builder) -> Result<(), BuildError> {
    let reg = b.registry();
    reg.kind("block");
    reg.ids(
        "block",
        [
            "base:boiler_small_t0",
            "base:boiler_brick_controller_t2",
            "base:turbine_controller_t3",
            "base:generator_t2",
            "base:gas_generator_t1",
            "base:solar_panel_t2",
            "base:wind_hub",
            "base:waterwheel_t0",
        ]
        .map(str::to_owned),
    )?;
    reg.kind("fluid");
    reg.ids("fluid", ["base:steam".to_owned()])?;
    Ok(())
}

impl Module for ThermalModule {
    fn id(&self) -> &'static str {
        THERMAL_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        register_thermal(b)?;
        b.system(ThermalSystem::empty())
    }
}

impl Module for ConfiguredThermal {
    fn id(&self) -> &'static str {
        THERMAL_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        register_thermal(b)?;
        if self.sharded {
            b.system(ShardedThermalSystem::empty())
        } else {
            b.system(ThermalSystem::empty())
        }
    }
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "thermal",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["thermal"],
    domains: &[THERMAL_ID],
};
