//! 挖掘、使用、拾取与箱包互转的提交：先落日志，再提交世界里的唯一写者，最后提交玩家表与容器。

use super::command::{AuthorityCommand, CommandReceipt};
use super::exec_act::Planned;
use super::handoff::Ledger;
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, bail, Result};
use mw_actions::base::BaseStages;
use mw_actions::HandoffKind;
use mw_journal::Handoff;
use mw_mod_drops::DROPS_ID;
use mw_mod_terrain::TerrainStage;
use mw_runtime::action::Stage;
use mw_runtime::{GroupCmd, Part as WorldPart, RawCmd};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{ChunkPos, CHUNK_SIZE};
use std::collections::BTreeSet;

fn chunk_of_cell(pos: [i32; 3]) -> ChunkPos {
    let [x, y, z] = pos.map(|v| v.div_euclid(CHUNK_SIZE));
    ChunkPos::new(x, y, z)
}

/// 整机会伸进隔壁区块，写到的每个区块都要有编辑权。
pub(super) fn may_write(
    st: &AuthorityState,
    ticket: &[u8; 32],
    terrain: &TerrainStage,
) -> Result<()> {
    let chunks: BTreeSet<ChunkPos> = terrain.iter().map(|(p, _)| chunk_of_cell(p)).collect();
    let mut chunks = chunks.into_iter();
    if chunks.any(|c| st.grants.can_edit(ticket, c).is_none()) {
        bail!("chunk access denied");
    }
    Ok(())
}

/// 提交：先落日志，再提交世界里的唯一写者（失败则状态未变，写作废标记），最后玩家表（不可失败）。
pub(super) fn commit(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
    planned: Planned,
) -> Result<CommandReceipt> {
    let (player, op, now, _) = who;
    let Planned { outcome, chunk } = planned;
    let handoff_kind = outcome.handoff;
    let BaseStages {
        player: player_stage,
        terrain,
        containers,
        drops,
    } = outcome.stages;
    let mut world_writes = Vec::new();
    if !terrain.is_empty() {
        let lines = terrain
            .iter()
            .map(|(p, b)| {
                let name = st
                    .block_names
                    .get(b.0 as usize)
                    .ok_or_else(|| anyhow!("block"))?;
                Ok(format!("place {} {} {} {name}", p[0], p[1], p[2]))
            })
            .collect::<Result<Vec<_>>>()?;
        world_writes.push((TERRAIN_ID, lines.join("\n").into_bytes()));
    }
    if !Stage::is_empty(&drops) {
        world_writes.push((DROPS_ID, super::exec_throw::payload(st, player, &drops)?));
    }
    if world_writes.is_empty() && Stage::is_empty(&containers) && Stage::is_empty(&player_stage) {
        bail!("empty outcome");
    }
    let placed = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .map_or(0, |(_, t)| t.placements);
    // 回执在提交前就可确定：有世界写者时取首个世界写者修订加一（地形与掉落同组时地形在前），
    // 放置计数加地形行数；只改容器时是目标容器的修订加一。写进日志，重放后与崩溃前一致。
    let expected = match world_writes.first() {
        Some((target, _)) => CommandReceipt {
            chunk,
            revision: st.world.revision(target).unwrap_or(0) + 1,
            placements: placed + terrain.len() as u64,
        },
        None => CommandReceipt {
            chunk,
            revision: match cmd {
                AuthorityCommand::Container { pos, .. } => st.chests.pos_rev(*pos) + 1,
                _ => 0,
            },
            placements: placed,
        },
    };
    let mut parts = Vec::new();
    for (target, payload) in &world_writes {
        parts.push(st.world_part(target, (player.0, op.0), payload));
    }
    parts.extend(st.player_part(player, &player_stage));
    parts.extend(st.chest_part(&containers));
    let handoff = match handoff_kind {
        Some(HandoffKind::Pickup) => Handoff::Pickup,
        Some(HandoffKind::BreakContainer) => Handoff::Unbox,
        Some(HandoffKind::ContainerTransfer) => Handoff::Transfer,
        Some(HandoffKind::Relic) => Handoff::Relic,
        None => Handoff::None,
    };
    let game_op = (player, op, st.world.now_ms(), who.3);
    let logged = st.log_parts(Ledger::Command, game_op, handoff, parts, &expected.encode())?;
    let mut receipt = expected;
    if world_writes.len() == 1 {
        let (target, payload) = world_writes.pop().unwrap();
        let expected_revision = st.world.revision(target).unwrap_or(0);
        match st.world.submit(RawCmd {
            target: target.into(),
            player: player.0,
            op: op.0,
            expected_revision,
            payload,
        }) {
            Ok(r) => receipt.revision = r.revision,
            Err(e) => {
                st.void_logged(logged, player, op, now);
                bail!("submit failed: {e:?}");
            }
        }
    } else if world_writes.len() > 1 {
        let group_parts = world_writes
            .into_iter()
            .map(|(target, payload)| WorldPart {
                target: target.into(),
                expected_revision: st.world.revision(target).unwrap_or(0),
                payload,
            })
            .collect();
        match st.world.submit_group(GroupCmd {
            player: player.0,
            op: op.0,
            parts: group_parts,
        }) {
            Ok(rs) => {
                if let Some(first) = rs.first() {
                    receipt.revision = first.revision;
                }
            }
            Err(e) => {
                st.void_logged(logged, player, op, now);
                bail!("submit failed: {e:?}");
            }
        }
    }
    // 世界写者已成功；玩家表与容器的提交对已核对的修订不可失败。
    st.players.commit_stage(player_stage, st.world.now_ms());
    st.chests.commit(containers, st.world.now_ms());
    for (pos, block) in terrain.iter() {
        st.track_vacuum_block(
            pos,
            Some(block) == st.block_table.id(mw_factory_host::VACUUM_BLOCK),
        );
    }
    let touched: BTreeSet<ChunkPos> = terrain.iter().map(|(p, _)| chunk_of_cell(p)).collect();
    for pos in touched {
        st.mark_chunk_dirty(pos);
    }
    receipt.placements = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .map_or(0, |(_, t)| t.placements);
    debug_assert_eq!(receipt, expected);
    Ok(receipt)
}
