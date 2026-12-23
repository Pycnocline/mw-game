//! 放置方块命令：要求玩家持有对应物品并扣一，触达距离以服务端权威位姿为准。
//!
//! 先在玩家副本上核对并暂存扣料，再提交地形（唯一写者，失败时状态未变），最后提交玩家表。
//! 被拒时把“未执行”封存在原操作号下。

use super::act_terrain::LocalTerrain;
use super::act_views::DropsSnap;
use super::command::{AuthorityCommand, CommandReceipt};
use super::handoff::Ledger;
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, Context, Result};
use mw_actions::base::BaseViews;
use mw_actions::reach::check_reach;
use mw_journal::Handoff;
use mw_mod_containers::ContainersStage;
use mw_mod_player::{Intent, Op, PlayerDomain, PlayerStage};
use mw_runtime::action::PlaceGate;
use mw_runtime::action::ResKey;
use mw_runtime::{Domain, RawCmd};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::ChunkPos;

/// 已通过票据与会话准入的放置命令。
pub(super) fn run_place(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    match check(st, ticket, player, cmd, now) {
        Ok(take) => submit(st, (player, op, now, digest), cmd, take),
        Err(_) => {
            let saved = st.seal_not_executed(player, op, digest, now);
            st.sessions.disconnected(player, now);
            saved?;
            Err(crate::RequestError::Rejected.into())
        }
    }
}

/// 写入前的全部核对，通过则给出玩家扣料差量。不改任何状态。
fn check(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    player: PlayerId,
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<(PlayerStage, ContainersStage)> {
    let AuthorityCommand::PlaceBlock { pos, block } = cmd else {
        return Err(anyhow!("not a place command"));
    };
    let target = cmd.chunk_pos();
    let loaded = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .and_then(|(_, t)| t.chunks.get(&target))
        .is_some_and(|chunk| {
            let cell = mw_world::BlockPos::new(pos[0], pos[1], pos[2]);
            let old = chunk.get(cell.local());
            Some(old) != st.block_table.id(block)
                && Some(old) != st.block_table.id(mw_factory_host::VACUUM_BLOCK)
                && (block != mw_factory_host::VACUUM_BLOCK || old == mw_world::AIR)
        });
    if !st.block_names.contains(block)
        || st.grants.can_edit(ticket, target).is_none()
        || !st.claims_allow_edit(player, *pos)
        || !loaded
    {
        return Err(anyhow!("place not allowed"));
    }
    if let Some(id) = st.block_table.id(block) {
        st.gate_charges(player, &[(*pos, id)])?;
    }
    if st.chests.containers.locks.get(*pos).is_some() || st.chests.containers.get(*pos).is_some() {
        return Err(anyhow!("container occupied"));
    }
    st.ensure_player(player, ticket, now)?;
    if st.chests.containers.disposals.get(*pos).is_some() {
        return Err(anyhow!("先拆除原弃置点"));
    }
    let snap = st.players.snap_pose(player, st.player_pose(player));
    // 放置需要的物品：方块名对应的物品，物品表里没有（例如空气）则不可放。
    let item = mw_sandbox::mapping::item_for_block(st.players.registry(), block)
        .context("block has no item")?;
    let empty = LocalTerrain::gather(
        st.world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("terrain unavailable")?
            .1,
        &st.block_table,
        &st.chunk_revs,
        [0; 3],
        [-1; 3],
    );
    let (boxes, drops) = (st.chests.snap(&[*pos]), DropsSnap::new(None, 0));
    let views = BaseViews {
        player: &snap,
        terrain: &empty,
        containers: &boxes,
        drops: &drops,
        gate: &mw_runtime::action::OpenGate,
    };
    let eye = views.eye(player.0).context("player missing")?;
    check_reach(eye, *pos, views.reach(player.0)).map_err(|r| anyhow!("rejected: {r:?}"))?;
    let creative = views
        .player
        .core(player.0)
        .is_some_and(|c| c.mode == mw_mod_player::Mode::Creative);
    let locked = PlaceGate::blocked(&st.place_rules().as_ref(), player.0, &item);
    if let Some(why) = locked.filter(|_| !creative) {
        st.notice_blocked(why);
        return Err(anyhow!("rejected: {why}"));
    }
    let intent = Intent {
        player: player.0,
        expect_rev: None,
        op: Op::Take {
            key: ResKey::plain(item),
            count: 1,
        },
    };
    let checked = PlayerDomain::check(&snap, &intent).map_err(|r| anyhow!("rejected: {r:?}"))?;
    let mut stage = PlayerStage::default();
    PlayerDomain::apply(&snap, &mut stage, &checked.plan)
        .map_err(|r| anyhow!("rejected: {r:?}"))?;
    // 放下的是箱子则同一次提交里创建空容器。
    let mut boxes_stage = ContainersStage::default();
    if mw_mod_containers::lock_slots(block).is_some() {
        boxes_stage.set_access(*pos, Some(mw_mod_containers::Access::placed(player.0)));
    }
    if let Some(id) = st.block_table.id(block) {
        st.chests
            .create_placed(&st.block_table, &[(*pos, id)], &mut boxes_stage)?;
    }
    Ok((stage, boxes_stage))
}

fn submit(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
    (take, boxes): (PlayerStage, ContainersStage),
) -> Result<CommandReceipt> {
    let (player, op, now, _) = who;
    let payload = cmd.to_runtime_payload();
    let expected_revision = st.world.revision(TERRAIN_ID).unwrap_or(0);
    // 回执在提交前就可确定：修订加一，放置计数加一行数。先写进日志，重放后与崩溃前一致。
    let lines = payload.split(|b| *b == b'\n').count() as u64;
    let before = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .map_or(0, |(_, t)| t.placements);
    let expected = CommandReceipt {
        chunk: cmd.chunk_pos(),
        revision: expected_revision + 1,
        placements: before + lines,
    };
    let mut parts = vec![st.world_part(TERRAIN_ID, (player.0, op.0), &payload)];
    parts.extend(st.player_part(player, &take));
    parts.extend(st.chest_part(&boxes));
    let logged = st
        .log_parts(
            Ledger::Command,
            (player, op, st.world.now_ms(), who.3),
            Handoff::None,
            parts,
            &expected.encode(),
        )
        .inspect_err(|_| {
            st.sessions.abort(player, op);
            st.sessions.disconnected(player, now);
        })?;
    let res = st.world.submit(RawCmd {
        target: TERRAIN_ID.into(),
        player: player.0,
        op: op.0,
        expected_revision,
        payload,
    });
    let world_receipt = match res {
        Ok(r) => r,
        Err(err) => {
            st.void_logged(logged, player, op, now);
            st.sessions.abort(player, op);
            st.sessions.disconnected(player, now);
            return Err(anyhow!("command failed: {err:?}"));
        }
    };
    let receipt = parse_receipt(&world_receipt)?;
    debug_assert_eq!(receipt, expected);
    // 地形已写入，玩家扣料对已核对的修订不可失败。
    st.players.commit_stage(take, st.world.now_ms());
    st.chests.commit(boxes, st.world.now_ms());
    if let AuthorityCommand::PlaceBlock { pos, block } = cmd {
        st.track_vacuum_block(*pos, block == mw_factory_host::VACUUM_BLOCK);
        st.xp.mark_placed(*pos, block);
    }
    st.sessions
        .commit(player, op, receipt.encode().to_vec())
        .map_err(|_| anyhow!("session commit failed"))?;
    st.sessions.disconnected(player, now);
    if world_receipt.revision > expected_revision {
        st.mark_chunk_dirty(receipt.chunk);
    }
    Ok(receipt)
}

pub(super) fn parse_receipt(world_receipt: &mw_runtime::Receipt) -> Result<CommandReceipt> {
    let out: &[u8; 20] = world_receipt
        .output
        .as_slice()
        .try_into()
        .context("unexpected terrain receipt")?;
    let chunk = ChunkPos::new(
        i32::from_le_bytes(out[0..4].try_into()?),
        i32::from_le_bytes(out[4..8].try_into()?),
        i32::from_le_bytes(out[8..12].try_into()?),
    );
    let placements = u64::from_le_bytes(out[12..20].try_into()?);
    Ok(CommandReceipt {
        chunk,
        revision: world_receipt.revision,
        placements,
    })
}
