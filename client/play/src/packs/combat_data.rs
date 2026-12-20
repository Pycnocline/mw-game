//! 战斗玩法包的客户端常量与生物类型注册。规格、物品与配方在 `mw-mod-combat` 的 `host` 模块，与服务端共用。

use crate::pack::ActorTypeReg;
use mw_mod_combat::host::MOB_SPEC;

pub use mw_mod_combat::host::{
    BONE_ITEM, COMBAT_ITEMS_JSON, COMBAT_RECIPES_JSON, COMBAT_STATE_DOMAIN, IRON_SWORD,
    MOB_ARCHER_KIND, MOB_KINDS, MOB_WANDERER_KIND, WOODEN_SWORD,
};

/// 战斗玩法包的稳定唯一标识。
pub const COMBAT_PACK_ID: &str = "base:pack_combat";

pub(crate) fn actor_regs() -> Vec<ActorTypeReg> {
    vec![
        // 近战僵尸类：苔绿色，一眼看出是敌怪，也和下面的骷髅区分开。
        ActorTypeReg {
            kind: MOB_WANDERER_KIND,
            spec: MOB_SPEC,
            tile_block: "base:moss_stone",
        },
        // 远程骷髅类：石灰白。
        ActorTypeReg {
            kind: MOB_ARCHER_KIND,
            spec: MOB_SPEC,
            tile_block: "base:limestone",
        },
    ]
}
