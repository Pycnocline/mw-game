//! 战斗玩法包的客户端常量与生物类型注册。规格、物品与配方在 `mw-mod-combat` 的 `host` 模块，与服务端共用。

use crate::pack::ActorTypeReg;
pub use mw_mod_combat::host::{
    BONE_ITEM, COMBAT_STATE_DOMAIN, HOUND_KIND, HOUND_TAME_ITEM, IRON_SWORD, MOB_ARCHER_KIND,
    MOB_BLINKER_KIND, MOB_KINDS, MOB_SHOCKER_KIND, MOB_WANDERER_KIND, SHOCK_POWDER_ITEM,
    WOODEN_SWORD,
};

/// 战斗玩法包的稳定唯一标识。
pub const COMBAT_PACK_ID: &str = "base:pack_combat";

pub(crate) fn actor_regs() -> Vec<ActorTypeReg> {
    // 敌怪种类与规格来自共享注册表；这里只补单机渲染用的贴图方块。
    crate::packs::registered::content(mw_mod_combat::MANIFEST.id)
        .actor_kinds()
        .into_iter()
        .map(|k| ActorTypeReg {
            kind: k.kind,
            spec: k.spec,
            tile_block: tile_block(k.kind),
        })
        .collect()
}

/// 近战僵尸类：苔绿色，一眼看出是敌怪；远程骷髅石灰白，震荡者砂黄色，瞬移幼体深灰色，工作犬灰色。
fn tile_block(kind: &str) -> &'static str {
    if kind == MOB_ARCHER_KIND {
        "base:limestone"
    } else if kind == MOB_SHOCKER_KIND {
        "base:sandstone"
    } else if kind == HOUND_KIND {
        "base:stone"
    } else if kind == MOB_BLINKER_KIND {
        "base:deep_stone"
    } else {
        "base:moss_stone"
    }
}
