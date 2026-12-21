//! 组装工具、背包扩容过滤与夜间暗度/泛光灯接线模块。
//!
//! 仅依赖 `mw-runtime`、`mw-gear` 与 `mw-wear`，不直接依赖 `mw-save` 或其他 `mw-mod-*` 模块；
//! 托管模块工具锻造/磨损/修复、背包扩容过滤吸附、泛光灯照明与功耗积分、`ToolEvent` 事件发布、只读快照与二进制持久化。
//!
//! 随身工具、扩展背包和照明设备按编号寻址。只有固定装备架使用独立位置域
//! `base:gear_rack`，命令为 `place x y z`、`melt x y z 材料 份数`、
//! `assemble x y z 形状 刃 柄 箍`、`mine x y z 等级 硬度`、`repair x y z 份数`、
//! `unequip x y z`、`fill x y z 罐号 液体 毫升` 和 `refuel x y z 罐号`。
//!
//! 随身工具另有 `tool_mod 编号 haste|reinforce 等级`（或 `timber`）、`kit_use 编号 游戏日`、
//! `tool_dig 编号 硬度等级 方块值`、`tool_attack 编号 基础伤害`、`dummy_hit 木桩 编号 基础伤害`、
//! `tool_ore 编号 矿石 熔炼产物|-`、`trinket_equip 饰品`、`trinket_unequip 饰品`；
//! 后期组：`later_craft 编号 mattock|cleaver 刃 柄 箍`、`later_use 编号 磨损`、
//! `later_dig 编号 dirt|sand|gravel|wood|rock 硬度等级 方块值`、`later_dismantle 编号`、`shard_smelt 材料`、
//! `mold_press 形状 有木部件0|1`、`blade_cast 材料 形状`、`melee_equip sword|spear|cleaver`、
//! `chest_put 标识`、`later_tip 编号`。
//! 护甲：`armor_assemble 编号 部位 甲片 衬里 扣件 甲片份数`、`armor_mod 编号 step|fireproof|featherfall|breath`、
//! `armor_equip 编号`、`armor_unequip 部位`、`armor_wear 编号 磨损`、`armor_repair 编号 点数`、
//! `armor_fall 基础伤害`、`armor_lava`、`armor_scrap 编号`。
//! 动力服：`suit_fit 部件 [容量]`、`suit_remove 槽位`、`suit_power 槽位 电量`、`suit_charge 秒`、
//! `suit_switch 槽位 0|1`、`suit_dig area|precise 连挖格数`、`suit_thrust 模式 秒`、`suit_hover 0|1`、
//! `suit_relay 0|1`、`suit_shield 伤害`、`suit_vials 支数`、`suit_medkit 耗电`、`suit_status`。
//! 区域建造器：`area_build 编号 l1|l2|l3`、`area_upgrade 编号 rate|saving`、`area_link 编号 0|1`、
//! `area_measure 两角`、`area_stake x y z`、`area_stake_clear`。
//! 蓝图与投影：`bp_import overwrite|save_as 文本`、`bp_export|bp_share 名称`、`bp_switch 名称`、
//! `bp_load 名称 旋转次数 翻转 x y z`、`bp_unload`、`bp_reload`、`bp_mode`、`bp_layer 增量`、
//! `bp_display visible|opacity|highlight 值`。
//!
//! 要读写真实世界、背包与能量的操作不走文本命令，而是 `GearSystem` 上带宿主参数的方法：
//! `area_run`、`area_undo`、`area_move`、`area_route`、`area_config_copy`、`area_config_paste`、`bp_scan`、`bp_projection`、`bp_status`、`bp_materials`。宿主实现
//! [`host`] 里的小接口（[`host::AreaHost`]、[`host::BlueprintHost`]），本模块不认识世界或背包的具体类型。
//! 材料特性（坚韧、轻巧、自愈、锋利、导热）按刃部材料自动生效，自愈随游戏时间结算。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod cmd_ext;
mod codec;
mod codec_ext;
mod commands;
mod extra;
mod forge;
pub mod host;
mod later;
mod model;
mod outfit;
mod persist;
mod rack;
pub use rack::{GearView, RackSnapshot, RACK_ID};
mod system;

use mw_runtime::{BuildError, Builder, Module};

pub use later::{
    AreaBuilderView, AreaLaterView, ArmorLaterView, ArmorPieceView, BlueprintLaterView,
    LaterToolView, LaterView, ProjectionView, SuitLaterView, SuitPartView, ToolsLaterView,
};
pub use model::{BagView, DummyView, GearSnapshot, LampView, ToolEvent, ToolView, TrinketView};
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
