//! 铭刻台原子执行：铭刻（装备或空白卷轴转铭文卷轴）与手动重调候选池。

use super::tx::{apply_all, map_ench_err, replace_ench_key, require_station, EnchantOutcome};
use super::xp::{catalyst_item, EnchantStation};
use mw_enchant::{
    cost_reroll, encode_ench, fnv1a64, generate_preview, plan_inscribe, scan_resonance,
    EnchantData, PreviewSeed, ResonanceSummary, RouteOffer, ENCH_DATA_KEY,
};
use mw_mod_player::{Op, PlayersState};
use mw_mod_terrain::TerrainRead;
use mw_runtime::action::{Reject, ResKey};

/// 对 `table_pos` 周围 323 格（`dx,dz ∈ [-4,4], dy ∈ [-1,2]`，排除原点）执行确定性共鸣阵扫描。
pub fn scan_table_resonance(terrain: &dyn TerrainRead, table_pos: [i32; 3]) -> ResonanceSummary {
    scan_resonance(|[dx, dy, dz]| {
        let pos = [
            table_pos[0].checked_add(dx)?,
            table_pos[1].checked_add(dy)?,
            table_pos[2].checked_add(dz)?,
        ];
        let block = terrain.block(pos)?;
        Some(terrain.break_spec(block)?.name)
    })
}

fn preview_seed(
    world_seed: u64,
    player: u64,
    ench_nonce: u64,
    table_pos: [i32; 3],
    resonance_hash: u64,
) -> PreviewSeed {
    let mut pos_bytes = [0u8; 12];
    pos_bytes[0..4].copy_from_slice(&table_pos[0].to_le_bytes());
    pos_bytes[4..8].copy_from_slice(&table_pos[1].to_le_bytes());
    pos_bytes[8..12].copy_from_slice(&table_pos[2].to_le_bytes());
    PreviewSeed {
        world_seed,
        player_id_hash: fnv1a64(&player.to_le_bytes()),
        ench_nonce,
        table_pos_hash: fnv1a64(&pos_bytes),
        resonance_hash,
    }
}

/// 预览铭刻台当前的三路线候选池（单机与服务端共用，纯只读）。
pub fn preview_at(
    players: &PlayersState,
    player: u64,
    terrain: &dyn TerrainRead,
    table_pos: [i32; 3],
    slot: u16,
    world_seed: u64,
) -> Result<(ResonanceSummary, Vec<RouteOffer>), Reject> {
    require_station(terrain, table_pos, EnchantStation::InscriptionTable)?;
    let core = players.core(player).ok_or(Reject::Missing)?;
    let stack = core
        .active()
        .inv
        .get(usize::from(slot))
        .ok_or(Reject::Missing)?;
    let target = players
        .registry()
        .enchant_target(stack.item)
        .ok_or(Reject::Invalid("该物品不可铭刻"))?;
    let resonance = scan_table_resonance(terrain, table_pos);
    let seed = preview_seed(
        world_seed,
        player,
        core.progress.ench_nonce,
        table_pos,
        resonance.hash,
    );
    let offers = generate_preview(&seed, &resonance, target);
    Ok((resonance, offers))
}

pub(super) fn run_inscribe(
    players: &PlayersState,
    player: u64,
    terrain: &dyn TerrainRead,
    (table_pos, slot, route_index, world_seed): ([i32; 3], u16, u8, u64),
) -> Result<EnchantOutcome, Reject> {
    require_station(terrain, table_pos, EnchantStation::InscriptionTable)?;
    let core = players.core(player).ok_or(Reject::Missing)?;
    let reg = players.registry();
    let stack = core
        .active()
        .inv
        .get(usize::from(slot))
        .ok_or(Reject::Missing)?;
    let target = reg
        .enchant_target(stack.item)
        .ok_or(Reject::Invalid("该物品不可铭刻"))?;
    let is_blank_scroll = reg.get(stack.item).key == "blank_scroll";
    if reg.get(stack.item).key == "inscribed_scroll" {
        return Err(Reject::Invalid("铭文卷轴不可再次铭刻"));
    }
    if !is_blank_scroll && !reg.can_enchant(stack.item) {
        return Err(Reject::Invalid("仅不可堆叠装备或空白卷轴可铭刻"));
    }
    let existing = if is_blank_scroll {
        if stack.data.is_some() {
            return Err(Reject::Invalid("空白卷轴不应携带附加数据"));
        }
        EnchantData::default()
    } else {
        let d = reg
            .enchant_data(stack)
            .map_err(map_ench_err)?
            .unwrap_or_default();
        if !d.entries.is_empty() {
            return Err(Reject::Conflict);
        }
        d
    };
    let resonance = scan_table_resonance(terrain, table_pos);
    let seed = preview_seed(
        world_seed,
        player,
        core.progress.ench_nonce,
        table_pos,
        resonance.hash,
    );
    let offers = generate_preview(&seed, &resonance, target);
    let offer = offers
        .get(usize::from(route_index))
        .ok_or(Reject::Invalid("候选路线不可用"))?;
    let mut plan = plan_inscribe(target, &existing, offer).map_err(map_ench_err)?;
    if is_blank_scroll {
        // 空白卷轴铭刻出的铭文卷轴直接封顶拓印次数，防止经卷轴二次拓印复制。
        plan.result.imprints_used = mw_enchant::MAX_IMPRINTS;
    }
    if core.progress.xp < plan.xp_cost {
        return Err(Reject::Invalid("历练点数不足"));
    }
    let cat_key = ResKey::plain(catalyst_item(offer.catalyst_lineage));
    let encoded = encode_ench(&plan.result).map_err(map_ench_err)?;
    let mut ops = Vec::with_capacity(5);
    if is_blank_scroll {
        ops.push(Op::TakeSlot {
            slot,
            key: ResKey::plain("blank_scroll"),
            count: 1,
        });
        ops.push(Op::Take {
            key: cat_key,
            count: plan.catalyst_count,
        });
        let scroll_key = ResKey::new(
            "inscribed_scroll",
            vec![(ENCH_DATA_KEY.to_owned(), encoded.clone())],
        );
        ops.push(Op::Give {
            key: scroll_key,
            count: 1,
        });
    } else {
        let from = crate::base::keys::res_key(reg, stack);
        let (to, _) = replace_ench_key(reg, stack, Some(&plan.result))?;
        ops.push(Op::Take {
            key: cat_key,
            count: plan.catalyst_count,
        });
        ops.push(Op::RewriteSlot { slot, from, to });
    }
    ops.push(Op::SpendXp {
        amount: plan.xp_cost,
    });
    ops.push(Op::BumpEnchNonce);
    let stage = apply_all(players, player, ops)?;
    Ok(EnchantOutcome {
        stage,
        xp_delta: -(plan.xp_cost as i64),
        ench_nonce: core.progress.ench_nonce.saturating_add(1),
        resulting_ench: Some(encoded),
        preview: Some(offers),
        resonance: Some(resonance),
    })
}

pub(super) fn run_retune(
    players: &PlayersState,
    player: u64,
    terrain: &dyn TerrainRead,
    table_pos: [i32; 3],
) -> Result<EnchantOutcome, Reject> {
    require_station(terrain, table_pos, EnchantStation::InscriptionTable)?;
    let core = players.core(player).ok_or(Reject::Missing)?;
    let (xp_cost, mat_key, mat_count) = cost_reroll();
    if core.progress.xp < xp_cost {
        return Err(Reject::Invalid("历练点数不足"));
    }
    let ops = vec![
        Op::Take {
            key: ResKey::plain(mat_key),
            count: mat_count,
        },
        Op::SpendXp { amount: xp_cost },
        Op::BumpEnchNonce,
    ];
    let stage = apply_all(players, player, ops)?;
    Ok(EnchantOutcome {
        stage,
        xp_delta: -(xp_cost as i64),
        ench_nonce: core.progress.ench_nonce.saturating_add(1),
        resulting_ench: None,
        preview: None,
        resonance: None,
    })
}
