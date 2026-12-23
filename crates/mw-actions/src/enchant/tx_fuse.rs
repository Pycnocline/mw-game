//! 重铸融合台原子执行：转移/合并、同级升阶与印模拓印。

use super::tx::{apply_all, map_ench_err, replace_ench_key, require_station, EnchantOutcome};
use super::xp::EnchantStation;
use mw_enchant::{
    base_capacity, encode_ench, plan_imprint, plan_transfer, plan_upgrade, used_capacity,
    EnchantData, ENCH_DATA_KEY,
};
use mw_mod_player::{Op, PlayersState};
use mw_mod_terrain::TerrainRead;
use mw_runtime::action::{Reject, ResKey};

pub(super) fn run_fuse(
    players: &PlayersState,
    player: u64,
    terrain: &dyn TerrainRead,
    (forge_pos, dst_slot, src_slot, entry_id, upgrade_only): ([i32; 3], u16, u16, &str, bool),
) -> Result<EnchantOutcome, Reject> {
    require_station(terrain, forge_pos, EnchantStation::FusionForge)?;
    if dst_slot == src_slot {
        return Err(Reject::Invalid("源与目标槽位不能相同"));
    }
    let core = players.core(player).ok_or(Reject::Missing)?;
    let reg = players.registry();
    let dst = core
        .active()
        .inv
        .get(usize::from(dst_slot))
        .ok_or(Reject::Missing)?;
    let src = core
        .active()
        .inv
        .get(usize::from(src_slot))
        .ok_or(Reject::Missing)?;
    if !reg.can_enchant(dst.item) || reg.get(dst.item).key == "inscribed_scroll" {
        return Err(Reject::Invalid("目标物品不可作为融合目标"));
    }
    let dst_target = reg
        .enchant_target(dst.item)
        .ok_or(Reject::Invalid("目标物品不可铭刻"))?;
    let src_is_scroll = reg.get(src.item).key == "inscribed_scroll";
    let src_target = reg
        .enchant_target(src.item)
        .ok_or(Reject::Invalid("源物品不可提供词条"))?;
    let dst_data = reg
        .enchant_data(dst)
        .map_err(map_ench_err)?
        .unwrap_or_default();
    let src_data = reg
        .enchant_data(src)
        .map_err(map_ench_err)?
        .ok_or(Reject::Missing)?;

    let (dst_result, xp_cost) = if upgrade_only {
        let plan =
            plan_upgrade(dst_target, &dst_data, &src_data, entry_id).map_err(map_ench_err)?;
        (plan.dst_result, plan.xp_cost)
    } else {
        let plan =
            plan_transfer(dst_target, &dst_data, &src_data, entry_id).map_err(map_ench_err)?;
        (plan.dst_result, plan.xp_cost)
    };
    if core.progress.xp < xp_cost {
        return Err(Reject::Invalid("历练点数不足"));
    }

    let mut ops = Vec::with_capacity(4);
    ops.push(Op::Take {
        key: ResKey::plain("quartz"),
        count: 1,
    });
    if src_is_scroll {
        let src_key = crate::base::keys::res_key(reg, src);
        ops.push(Op::TakeSlot {
            slot: src_slot,
            key: src_key,
            count: 1,
        });
    } else {
        // 源为装备时绝不静默丢弃本体或其他 ItemData 字段：只剥离被转移的词条。
        if entry_id == "curse_unstable" && used_capacity(&src_data) > base_capacity(src_target) {
            return Err(Reject::Invalid("源装备超出基础容量，无法转出易散铭印"));
        }
        let mut src_after: EnchantData = src_data;
        src_after.entries.retain(|e| e.id != entry_id);
        let src_from = crate::base::keys::res_key(reg, src);
        let (src_to, _) =
            replace_ench_key(reg, src, (!src_after.is_empty()).then_some(&src_after))?;
        ops.push(Op::RewriteSlot {
            slot: src_slot,
            from: src_from,
            to: src_to,
        });
    }
    let dst_from = crate::base::keys::res_key(reg, dst);
    let (dst_to, encoded) = replace_ench_key(reg, dst, Some(&dst_result))?;
    ops.push(Op::RewriteSlot {
        slot: dst_slot,
        from: dst_from,
        to: dst_to,
    });
    ops.push(Op::SpendXp { amount: xp_cost });

    let stage = apply_all(players, player, ops)?;
    Ok(EnchantOutcome {
        stage,
        xp_delta: -(xp_cost as i64),
        ench_nonce: core.progress.ench_nonce,
        resulting_ench: encoded,
        preview: None,
        resonance: None,
    })
}

pub(super) fn run_imprint(
    players: &PlayersState,
    player: u64,
    terrain: &dyn TerrainRead,
    forge_pos: [i32; 3],
    src_slot: u16,
    entry_id: &str,
) -> Result<EnchantOutcome, Reject> {
    require_station(terrain, forge_pos, EnchantStation::FusionForge)?;
    let core = players.core(player).ok_or(Reject::Missing)?;
    let reg = players.registry();
    let src = core
        .active()
        .inv
        .get(usize::from(src_slot))
        .ok_or(Reject::Missing)?;
    if !reg.can_enchant(src.item) || reg.get(src.item).key == "inscribed_scroll" {
        return Err(Reject::Invalid("该物品不可拓印"));
    }
    let src_data = reg
        .enchant_data(src)
        .map_err(map_ench_err)?
        .ok_or(Reject::Missing)?;
    let plan = plan_imprint(&src_data, entry_id).map_err(map_ench_err)?;
    if core.progress.xp < plan.xp_cost {
        return Err(Reject::Invalid("历练点数不足"));
    }
    let src_from = crate::base::keys::res_key(reg, src);
    let (src_to, _) = replace_ench_key(reg, src, Some(&plan.src_result))?;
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
        Op::Take {
            key: ResKey::plain("quartz"),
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
