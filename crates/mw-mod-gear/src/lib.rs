//! 组装工具、背包扩容过滤与夜间暗度/泛光灯接线模块。
//!
//! 仅依赖 `mw-runtime`、`mw-gear` 与 `mw-wear`，不直接依赖 `mw-save` 或其他 `mw-mod-*` 模块；
//! 托管模块工具锻造/磨损/修复、背包扩容过滤吸附、泛光灯照明与功耗积分、`ToolEvent` 事件发布、只读快照与二进制持久化。
//!
//! 随身工具、扩展背包和照明设备按编号寻址。只有固定装备架使用独立位置域
//! `base:gear_rack`，命令为 `place x y z`、`melt x y z 材料 份数`、
//! `assemble x y z 形状 刃 柄 箍`、`mine x y z 等级 硬度`、`repair x y z 份数`、
//! `unequip x y z`、`fill x y z 罐号 液体 毫升` 和 `refuel x y z 罐号`。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod codec;
mod commands;
mod forge;
mod model;
mod persist;
mod rack;
pub use rack::{GearView, RackSnapshot, RACK_ID};
mod system;

use mw_runtime::{BuildError, Builder, Module};

pub use model::{BagView, GearSnapshot, LampView, ToolEvent, ToolView};
pub use mw_gear::Shape;
pub use mw_wear::{BagTier, Darkness, Dir};
pub use system::GearSystem;

/// 装备、背包与照明模块共用的稳定标识。
pub const GEAR_ID: &str = "base:gear";

const PACKS: [&str; 5] = [
    "base:pack_cloth",
    "base:pack_leather",
    "base:pack_reinforced",
    "base:pack_expedition",
    "base:pack_linked",
];

/// 将组装工具、扩展背包与夜间照明数值接入世界底座的模块。
#[derive(Clone, Copy, Debug, Default)]
pub struct GearModule;

impl Module for GearModule {
    fn id(&self) -> &'static str {
        GEAR_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let r = b.registry();
        r.kind("item");
        r.kind("block");
        r.ids(
            "block",
            ["base:tool_rack", "base:lamp_post", "base:floodlight"].map(String::from),
        )?;
        r.ids("item", PACKS.map(String::from))?;
        r.ids("item", Shape::ALL.map(|s| format!("base:tool_{}", s.key())))?;
        forge::materials().map_err(BuildError::Invalid)?;
        b.system(GearSystem::empty())?;
        b.system(mw_runtime::sites::Sites::<rack::Rack>::new(b.seed()))
    }
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "gear",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["gear"],
    domains: &[GEAR_ID, RACK_ID],
};
