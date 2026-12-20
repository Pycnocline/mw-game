//! 战斗玩法包的客户端常量与生物类型注册。规格、物品与配方在 `mw-mod-combat` 的 `host` 模块，与服务端共用。

use crate::pack::ActorTypeReg;
use mw_mod_combat::host::MOB_SPEC;

pub use mw_mod_combat::host::{
    BONE_ITEM, COMBAT_ITEMS_JSON, COMBAT_RECIPES_JSON, COMBAT_STATE_DOMAIN, IRON_SWORD,
    MOB_WANDERER_KIND, WOODEN_SWORD,
};

/// 战斗玩法包的稳定唯一标识。
pub const COMBAT_PACK_ID: &str = "base:pack_combat";

pub(crate) fn actor_regs() -> Vec<ActorTypeReg> {
    vec![ActorTypeReg {
        kind: MOB_WANDERER_KIND,
        spec: MOB_SPEC,
        // 熔岩橙红：一眼看出是敌怪，不会和石头、矿石混淆。
        tile_block: "base:lava",
    }]
}
