//! 挖掘、使用与拾取的提交：先落日志，再提交世界里的唯一写者，最后提交玩家表。

use super::command::{AuthorityCommand, CommandReceipt};
use super::exec_act::Planned;
use super::handoff::Ledger;
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, bail, Result};
use mw_actions::base::BaseStages;
use mw_journal::Handoff;
use mw_mod_drops::DROPS_ID;
use mw_runtime::action::Stage;
use mw_runtime::RawCmd;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{ChunkPos, CHUNK_SIZE};

fn chunk_of_cell(pos: [i32; 3]) -> ChunkPos {
    let [x, y, z] = pos.map(|v| v.div_euclid(CHUNK_SIZE));
    ChunkPos::new(x, y, z)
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
    let BaseStages {
        player: player_stage,
        terrain,
        containers,
        drops,
    } = outcome.stages;
    // 宿主尚无容器状态，容器差量与“两个写者”都不可能出现，出现即拒绝。
    if !Stage::is_empty(&containers) || (!terrain.is_empty() && !Stage::is_empty(&drops)) {
        bail!("unsupported stage combination");
    }
    let (target, payload) = if !terrain.is_empty() {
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
        (TERRAIN_ID, lines.join("\n").into_bytes())
    } else if !Stage::is_empty(&drops) {
        (DROPS_ID, Stage::encode(&drops))
    } else {
        bail!("empty outcome");
    };
    let expected_revision = st.world.revision(target).unwrap_or(0);
    // 回执在提交前就可确定：世界修订加一，放置计数加地形行数。写进日志，重放后与崩溃前一致。
    let placed = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .map_or(0, |(_, t)| t.placements);
    let expected = CommandReceipt {
        chunk,
        revision: expected_revision + 1,
        placements: placed + terrain.len() as u64,
    };
    let mut parts = vec![st.world_part(target, (player.0, op.0), &payload)];
    parts.extend(st.player_part(player, &player_stage));
    // 拾取是跨分片交接，写完要落盘；其余操作只追加。
    let handoff = match cmd {
        AuthorityCommand::Pickup { .. } => Handoff::Pickup,
        _ => Handoff::None,
    };
    let logged = st.log_parts(Ledger::Command, who, handoff, parts, &expected.encode())?;
    let world_receipt = match st.world.submit(RawCmd {
        target: target.into(),
        player: player.0,
        op: op.0,
        expected_revision,
        payload,
    }) {
        Ok(r) => r,
        Err(e) => {
            st.void_logged(logged, player, op, now);
            bail!("submit failed: {e:?}");
        }
    };
    st.players.commit_stage(player_stage, st.world.now_ms());
    let touched: std::collections::BTreeSet<ChunkPos> =
        terrain.iter().map(|(p, _)| chunk_of_cell(p)).collect();
    for pos in touched {
        st.mark_chunk_dirty(pos);
    }
    let placements = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .map_or(0, |(_, t)| t.placements);
    let receipt = CommandReceipt {
        chunk,
        revision: world_receipt.revision,
        placements,
    };
    debug_assert_eq!(receipt, expected);
    Ok(receipt)
}
