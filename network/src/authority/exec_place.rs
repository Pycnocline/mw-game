//! 放置方块命令：要求玩家持有对应物品并扣一，触达距离以服务端权威位姿为准。
//!
//! 先在玩家副本上核对并暂存扣料，再提交地形（唯一写者，失败时状态未变），最后提交玩家表。
//! 被拒时把“未执行”封存在原操作号下。

use super::act_terrain::LocalTerrain;
use super::act_views::{DropsSnap, NoContainers};
use super::command::{AuthorityCommand, CommandReceipt};
use super::recovery::NOT_EXECUTED;
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, Context, Result};
use mw_actions::base::BaseViews;
use mw_actions::reach::{block_reach, check_reach};
use mw_mod_player::{Intent, Op, PlayerDomain, PlayerStage};
use mw_runtime::action::ResKey;
use mw_runtime::{Domain, RawCmd};
use mw_session::{OpId, PlayerId};
use mw_world::ChunkPos;

/// 已通过票据与会话准入的放置命令。
pub(super) fn run_place(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    player: PlayerId,
    op: OpId,
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    match check(st, ticket, player, cmd, now) {
        Ok(take) => submit(st, player, op, cmd, take, now),
        Err(_) => {
            let saved = st.sessions.commit(player, op, NOT_EXECUTED.to_vec());
            st.sessions.disconnected(player, now);
            saved.map_err(|_| anyhow!("session commit failed"))?;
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
) -> Result<PlayerStage> {
    let AuthorityCommand::PlaceBlock { pos, block } = cmd else {
        return Err(anyhow!("not a place command"));
    };
    let target = cmd.chunk_pos();
    let loaded = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .is_some_and(|(_, t)| t.chunks.contains_key(&target));
    if !st.block_names.contains(block) || st.grants.can_edit(ticket, target).is_none() || !loaded {
        return Err(anyhow!("place not allowed"));
    }
    st.ensure_player(player, ticket, now)?;
    let snap = st.players.snap(player, st.player_position(player));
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
    let (boxes, drops) = (NoContainers, DropsSnap::new(None, 0));
    let views = BaseViews {
        player: &snap,
        terrain: &empty,
        containers: &boxes,
        drops: &drops,
    };
    let eye = views.eye(player.0).context("player missing")?;
    check_reach(eye, *pos, block_reach()).map_err(|r| anyhow!("rejected: {r:?}"))?;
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
    Ok(stage)
}

fn submit(
    st: &mut AuthorityState,
    player: PlayerId,
    op: OpId,
    cmd: &AuthorityCommand,
    take: PlayerStage,
    now: u64,
) -> Result<CommandReceipt> {
    let expected_revision = st.world.revision(TERRAIN_ID).unwrap_or(0);
    let res = st.world.submit(RawCmd {
        target: TERRAIN_ID.into(),
        player: player.0,
        op: op.0,
        expected_revision,
        payload: cmd.to_runtime_payload(),
    });
    let world_receipt = match res {
        Ok(r) => r,
        Err(err) => {
            st.sessions.abort(player, op);
            st.sessions.disconnected(player, now);
            return Err(anyhow!("command failed: {err:?}"));
        }
    };
    let receipt = parse_receipt(&world_receipt)?;
    // 地形已写入，玩家扣料对已核对的修订不可失败。
    st.players.commit_stage(take, st.world.now_ms());
    st.sessions
        .commit(player, op, receipt.encode().to_vec())
        .map_err(|_| anyhow!("session commit failed"))?;
    st.sessions.disconnected(player, now);
    if world_receipt.revision > expected_revision {
        st.mark_chunk_dirty(receipt.chunk);
    }
    Ok(receipt)
}

fn parse_receipt(world_receipt: &mw_runtime::Receipt) -> Result<CommandReceipt> {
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
