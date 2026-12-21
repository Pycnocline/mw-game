//! 战斗包的地面设施接线：方块事件换成设施登记，整秒结算的结果落到单机的生物台账与世界。
//! 规则全在 `mw_mod_combat::host`（与服务端同一份），这里只读写单机世界。

use crate::packs::combat_data::BONE_ITEM;
use crate::PackContext;
use mw_mod_combat::host::CombatHost;
use mw_world::{BlockPos, BlockRegistry, WorldEvent, AIR};

/// 单机只有一名玩家，玩家键恒为 0。
const PLAYER_KEY: u64 = 0;

/// 方块变化换成设施登记：设施方块放下就登记，拆掉或换成别的方块就撤销。
pub(crate) fn sync_sites(host: &mut CombatHost, ctx: &PackContext<'_>, events: &[WorldEvent]) {
    for ev in events {
        if let WorldEvent::BlockChanged { pos, new, .. } = *ev {
            let name = ctx.registry.def(new).map_or("", |d| d.name.as_str());
            host.sync_block(ctx.now_ms, [pos.x, pos.y, pos.z], name);
        }
    }
}

/// 整秒结算：被陷阱击倒的敌怪移出台账并落骨头，被打垮的路障与护墙从世界里拿掉，警报器提示玩家。
pub(crate) fn settle_sites(host: &mut CombatHost, ctx: &mut PackContext<'_>) {
    let p = ctx.player_pos;
    let cell = [p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32];
    let out = host.settle(ctx.now_ms, &[(PLAYER_KEY, cell)]);
    for (id, loot) in out.killed {
        let Some(rec) = ctx.actors.remove(id) else {
            continue;
        };
        let at = rec.pose.pos_mm.map(|v| v.div_euclid(1_000));
        let _ = ctx.drop_by_key(BlockPos::new(at[0], at[1], at[2]), BONE_ITEM, loot);
    }
    if !out.alerted.is_empty() {
        ctx.notice(crate::i18n::tr("play.combat.siren"));
    }
}

/// 把被打垮的路障与护墙换成空气。
pub(crate) fn clear_broken(ctx: &mut PackContext<'_>, broken: &[[i32; 3]]) {
    for &[x, y, z] in broken {
        ctx.world.set_block(BlockPos::new(x, y, z), AIR);
    }
}
