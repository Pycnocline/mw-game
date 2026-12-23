//! 服务端历练发放辅助：天然矿石采掘（防刷）、熔炉输出取物与首次合成里程碑。

use super::command::AuthorityCommand;
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use mw_actions::enchant::furnace_pickup_xp;
use mw_items::{ItemRegistry, PlayerInv};
use mw_mod_containers::FURNACE_OUTPUT_SLOT;
use mw_mod_player::Op;
use mw_session::PlayerId;
use mw_world::{BlockPos, CHUNK_SIZE};
use std::collections::BTreeMap;

/// 动作执行前采集的历练结算快照。
pub(super) enum XpBefore {
    Break {
        pos: [i32; 3],
        name: String,
        hardness_ms: u32,
    },
    Use {
        pos: [i32; 3],
        face: u8,
        prev_block: Option<String>,
    },
    FurnaceOut {
        pos: [i32; 3],
        item: Option<(String, u32)>,
    },
    None,
}

pub(super) fn neighbor(pos: [i32; 3], face: u8) -> Option<[i32; 3]> {
    let (axis, step) = match face {
        0 => (0, 1),
        1 => (0, -1),
        2 => (1, 1),
        3 => (1, -1),
        4 => (2, 1),
        5 => (2, -1),
        _ => return None,
    };
    let mut out = pos;
    out[axis] = out[axis].checked_add(step)?;
    Some(out)
}

fn block_at(st: &AuthorityState, pos: [i32; 3]) -> Option<(String, u32)> {
    let snap = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID)?.1;
    let cell = BlockPos::new(pos[0], pos[1], pos[2]);
    let chunk = snap.chunks.get(&cell.chunk())?;
    let id = chunk.get(cell.local());
    let name = st.block_names.get(id.0 as usize)?.clone();
    let hardness_ms = st.block_table.spec(id).map_or(0, |s| s.hardness_ms);
    Some((name, hardness_ms))
}

fn furnace_out_at(st: &AuthorityState, pos: [i32; 3]) -> Option<(String, u32)> {
    let c = st.chests.containers.get(pos)?;
    if !c.is_furnace() {
        return None;
    }
    let slot = c
        .slots()
        .get(FURNACE_OUTPUT_SLOT as usize)
        .copied()
        .flatten()?;
    Some((st.players.registry().get(slot.item).key.clone(), slot.count))
}

/// 在权威动作提交前采样所需方块/熔炉信息。
pub(super) fn capture(st: &AuthorityState, player: PlayerId, cmd: &AuthorityCommand) -> XpBefore {
    if st.creative(player) {
        return XpBefore::None;
    }
    match *cmd {
        AuthorityCommand::Break { pos, .. } => {
            let Some((name, hardness_ms)) = block_at(st, pos) else {
                return XpBefore::None;
            };
            XpBefore::Break {
                pos,
                name,
                hardness_ms,
            }
        }
        AuthorityCommand::Use { pos, face, .. } => {
            let prev_block = neighbor(pos, face).and_then(|t| block_at(st, t).map(|(n, _)| n));
            XpBefore::Use {
                pos,
                face,
                prev_block,
            }
        }
        AuthorityCommand::Container { pos, .. } => XpBefore::FurnaceOut {
            pos,
            item: furnace_out_at(st, pos),
        },
        _ => XpBefore::None,
    }
}

/// 在权威动作提交成功后登记玩家放置的矿石或发放历练点数。
pub(super) fn settle(st: &mut AuthorityState, player: PlayerId, before: XpBefore) {
    let xp = match before {
        XpBefore::Break {
            pos,
            name,
            hardness_ms,
        } => st.xp.settle_break(pos, hardness_ms, &name),
        XpBefore::Use {
            pos,
            face,
            prev_block,
        } => {
            if let Some(target) = neighbor(pos, face) {
                if let Some((name, _)) = block_at(st, target) {
                    if prev_block.as_deref() != Some(name.as_str()) {
                        st.xp.mark_placed(target, &name);
                    }
                }
            }
            0
        }
        XpBefore::FurnaceOut {
            pos,
            item: Some((key, prev_count)),
        } => {
            let now_count = furnace_out_at(st, pos)
                .filter(|(k, _)| *k == key)
                .map_or(0, |(_, n)| n);
            if now_count < prev_count {
                furnace_pickup_xp(&key, prev_count - now_count)
            } else {
                0
            }
        }
        XpBefore::FurnaceOut { item: None, .. } | XpBefore::None => 0,
    };
    let _ = CHUNK_SIZE;
    award_xp(st, player, xp);
}

/// 统计主背包与光标上的物品数量（用于首次合成里程碑增量对比）。
pub(super) fn inv_counts(inv: &PlayerInv, reg: &ItemRegistry) -> BTreeMap<String, u32> {
    let mut out = BTreeMap::new();
    for s in inv.inv.slots().iter().flatten().chain(inv.cursor.0.iter()) {
        *out.entry(reg.get(s.item).key.clone()).or_insert(0) += s.count;
    }
    out
}

/// 把首次合成里程碑 `Op::AwardXp` 合并进 `stage`，确保单次原子提交与 `receipt.revision` 一致。
pub(super) fn merge_craft_xp(
    st: &mut AuthorityState,
    player: PlayerId,
    before: BTreeMap<String, u32>,
    stage: &mut mw_mod_player::PlayerStage,
) {
    let Some(core) = st.players.core(player).cloned() else {
        return;
    };
    let mut trial = mw_mod_player::PlayersState::new(st.players.reg.clone());
    trial.insert(player.0, core, 0);
    mw_mod_player::commit(&mut trial, stage.clone(), 0);
    let Some(after_core) = trial.core(player.0) else {
        return;
    };
    let after = inv_counts(after_core.active(), st.players.registry());
    let mut total = 0u64;
    for (key, n) in after {
        if n > before.get(&key).copied().unwrap_or(0) {
            total = total.saturating_add(st.xp.claim_first_craft(
                player.0,
                &key,
                st.players.registry(),
            ));
        }
    }
    if total > 0 {
        use mw_runtime::action::Domain;
        let _ = mw_mod_player::PlayerDomain::apply(
            &st.players.state,
            stage,
            &mw_mod_player::Plan {
                player: player.0,
                op: Op::AwardXp { amount: total },
            },
        );
    }
}

/// 把非零历练点数直接经 `PlayerDomain` 提交到权威玩家状态。
pub(super) fn award_xp(st: &mut AuthorityState, player: PlayerId, amount: u64) {
    if amount == 0 {
        return;
    }
    if let Ok(stage) = st.players.plan(player, Op::AwardXp { amount }, None) {
        let now_ms = st.world.now_ms();
        st.players.commit_player(player, stage, now_ms);
    }
}
