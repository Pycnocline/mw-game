//! 原地换档的提交：世界、工厂、玩家三个域一起落。规则在 `mw_actions::factory`。
//!
//! 日志里按“玩家、工厂、世界”排：重放先让工厂记下这格要换，再改方块，库存与设置才跟得过去。
//! 现场提交先写世界（唯一可能失败的一步，失败则整条作废），工厂与玩家在其后不会失败。

use super::command::{AuthorityCommand, CommandReceipt};
use super::handoff::Ledger;
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, bail, Result};
use mw_actions::factory::{FactoryStages, Kind};
use mw_actions::Outcome;
use mw_journal::Handoff;
use mw_runtime::action::PlaceGate;
use mw_runtime::RawCmd;
use mw_session::{Digest, OpId, PlayerId};

pub(super) fn is_upgrade(cmd: &AuthorityCommand) -> bool {
    matches!(cmd, AuthorityCommand::Factory { kind, .. } if *kind == Kind::Upgrade.code())
}

/// 规则之外的宿主核对：要有改这一区块的授权，新机器要过放置门槛（研究解锁之类）。
pub(super) fn admit(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    player: PlayerId,
    cmd: &AuthorityCommand,
) -> Result<()> {
    let AuthorityCommand::Factory { item, .. } = cmd else {
        bail!("not a factory command");
    };
    if st.grants.can_edit(ticket, cmd.chunk_pos()).is_none() {
        bail!("upgrade not allowed");
    }
    let creative = st
        .players
        .state
        .core(player.0)
        .is_some_and(|c| c.mode == mw_mod_player::Mode::Creative);
    let locked = PlaceGate::blocked(&st.place_rules().as_ref(), player.0, item);
    if let Some(why) = locked.filter(|_| !creative) {
        st.notice_blocked(why);
        bail!("rejected: {why}");
    }
    Ok(())
}

pub(super) fn commit(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
    outcome: Outcome<FactoryStages>,
) -> Result<CommandReceipt> {
    let (player, op, now, digest) = who;
    let AuthorityCommand::Factory { pos, item, .. } = cmd else {
        bail!("not a factory command");
    };
    let FactoryStages {
        base,
        factory: factory_stage,
    } = outcome.stages;
    let player_stage = base.player;
    let place = AuthorityCommand::PlaceBlock {
        pos: *pos,
        block: format!("base:{}", item.trim_start_matches("base:")),
    };
    let payload = place.to_runtime_payload();
    let world_rev = st.world.revision(TERRAIN_ID).unwrap_or(0);
    let placed = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .map_or(0, |(_, t)| t.placements);
    let host = st
        .factory
        .as_ref()
        .ok_or_else(|| anyhow!("no factory line"))?;
    let receipt = CommandReceipt {
        chunk: cmd.chunk_pos(),
        revision: host.rev() + 1,
        placements: 0,
    };
    let mut parts = Vec::new();
    parts.extend(st.player_part(player, &player_stage));
    parts.extend(st.factory_part(&factory_stage));
    parts.push(st.world_part(TERRAIN_ID, (player.0, op.0), &payload));
    let logged = st.log_parts(
        Ledger::Command,
        (player, op, now, digest),
        Handoff::None,
        parts,
        &receipt.encode(),
    )?;
    let written = st.world.submit(RawCmd {
        target: TERRAIN_ID.into(),
        player: player.0,
        op: op.0,
        expected_revision: world_rev,
        payload,
    });
    let written = match written {
        Ok(r) => r,
        Err(err) => {
            st.void_logged(logged, player, op, now);
            return Err(anyhow!("command failed: {err:?}"));
        }
    };
    debug_assert!(super::exec_place::parse_receipt(&written)?.placements > placed);
    let host = st
        .factory
        .as_mut()
        .ok_or_else(|| anyhow!("no factory line"))?;
    host.commit(&factory_stage)?;
    st.players.commit_stage(player_stage, st.world.now_ms());
    st.mark_chunk_dirty(cmd.chunk_pos());
    // 立刻让工厂看到新方块：存档不能停在“世界换了、工厂还没换”之间。
    st.sync_factory()?;
    Ok(receipt)
}
