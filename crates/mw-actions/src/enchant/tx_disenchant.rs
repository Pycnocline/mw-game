//! 祛魔解刻台原子执行：净洗返还、净化禁忌刻痕与抽印成卷。

use super::tx::{apply_all, map_ench_err, replace_ench_key, require_station, EnchantOutcome};
use super::xp::EnchantStation;
use mw_enchant::{encode_ench, plan_cleanse, plan_extract, ENCH_DATA_KEY};
use mw_mod_player::{Op, PlayersState};
use mw_mod_terrain::TerrainRead;
use mw_runtime::action::{Reject, ResKey};

pub(super) fn run_cleanse(
    players: &PlayersState,
    player: u64,
    terrain: &dyn TerrainRead,
    basin_pos: [i32; 3],
    slot: u16,
    entry_id: &str,
) -> Result<EnchantOutcome, Reject> {
    require_station(terrain, basin_pos, EnchantStation::DisenchantBasin)?;
    let core = players.core(player).ok_or(Reject::Missing)?;
    let reg = players.registry();
    let stack = core
        .active()
        .inv
        .get(usize::from(slot))
        .ok_or(Reject::Missing)?;
    if !reg.can_enchant(stack.item) || reg.get(stack.item).key == "inscribed_scroll" {
        return Err(Reject::Invalid("该物品不可净洗"));
    }
    let target = reg
        .enchant_target(stack.item)
        .ok_or(Reject::Invalid("该物品不可净洗"))?;
    let data = reg
        .enchant_data(stack)
        .map_err(map_ench_err)?
        .ok_or(Reject::Missing)?;
    let plan = plan_cleanse(target, &data, entry_id).map_err(map_ench_err)?;
    if plan.xp_cost > 0 && core.progress.xp < plan.xp_cost {
        return Err(Reject::Invalid("历练点数不足"));
    }
    let from = crate::base::keys::res_key(reg, stack);
    let (to, encoded) = replace_ench_key(
        reg,
        stack,
        (!plan.result.is_empty()).then_some(&plan.result),
    )?;
    let mut ops = vec![Op::RewriteSlot { slot, from, to }];
    let xp_delta = if plan.xp_cost > 0 {
        ops.push(Op::SpendXp {
            amount: plan.xp_cost,
        });
        -(plan.xp_cost as i64)
    } else if plan.xp_refund > 0 {
        ops.push(Op::AwardXp {
            amount: plan.xp_refund,
        });
        plan.xp_refund as i64
    } else {
        0
    };
    let stage = apply_all(players, player, ops)?;
    Ok(EnchantOutcome {
        stage,
        xp_delta,
        ench_nonce: core.progress.ench_nonce,
        resulting_ench: encoded,
        preview: None,
        resonance: None,
    })
}

pub(super) fn run_extract(
    players: &PlayersState,
    player: u64,
    terrain: &dyn TerrainRead,
    basin_pos: [i32; 3],
    src_slot: u16,
    entry_id: &str,
) -> Result<EnchantOutcome, Reject> {
    require_station(terrain, basin_pos, EnchantStation::DisenchantBasin)?;
    let core = players.core(player).ok_or(Reject::Missing)?;
    let reg = players.registry();
    let src = core
        .active()
        .inv
        .get(usize::from(src_slot))
        .ok_or(Reject::Missing)?;
    if !reg.can_enchant(src.item) || reg.get(src.item).key == "inscribed_scroll" {
        return Err(Reject::Invalid("该物品不可抽印"));
    }
    let target = reg
        .enchant_target(src.item)
        .ok_or(Reject::Invalid("该物品不可抽印"))?;
    let src_data = reg
        .enchant_data(src)
        .map_err(map_ench_err)?
        .ok_or(Reject::Missing)?;
    let plan = plan_extract(target, &src_data, entry_id).map_err(map_ench_err)?;
    if core.progress.xp < plan.xp_cost {
        return Err(Reject::Invalid("历练点数不足"));
    }
    let src_from = crate::base::keys::res_key(reg, src);
    let (src_to, _) = replace_ench_key(
        reg,
        src,
        (!plan.src_result.is_empty()).then_some(&plan.src_result),
    )?;
    let scroll_bytes = encode_ench(&plan.scroll).map_err(map_ench_err)?;
    let scroll_key = ResKey::new(
        "inscribed_scroll",
        vec![(ENCH_DATA_KEY.to_owned(), scroll_bytes.clone())],
    );
    let ops = vec![
        Op::Take {
            key: ResKey::plain("blank_scroll"),
            count: 1,
        },
        Op::RewriteSlot {
            slot: src_slot,
            from: src_from,
            to: src_to,
        },
        Op::Give {
            key: scroll_key,
            count: 1,
        },
        Op::SpendXp {
            amount: plan.xp_cost,
        },
    ];
    let stage = apply_all(players, player, ops)?;
    Ok(EnchantOutcome {
        stage,
        xp_delta: -(plan.xp_cost as i64),
        ench_nonce: core.progress.ench_nonce,
        resulting_ench: Some(scroll_bytes),
        preview: None,
        resonance: None,
    })
}
