//! 重生：死亡中的发令玩家满体征、补满饱腹，回到绑定且仍在的床边，否则回到出生点。规则与单机一致。
//!
//! 流程：体征域 `Respawn` 只在死亡后成立（活着时整条拒绝），饮食域补满饱腹，玩家域写入新位姿。
//! 落点：个人重生点带床且该处仍是床（区块已载入且方块是床）、脚下可站时回到床顶；床没了、区块不可用
//! 或落点被挡就回出生点（`find_spawn` 的安全地面）。重生点只记坐标与床位，不记维度，所以重生总在
//! 玩家当前所在的维度里：绑定的床在别的维度时，这里找不到床，同样回到本维度出生点。
//! 位置以服务端发布的位姿为准：提交后把在线位姿挪到落点（其他玩家下一次可见集合里就是新位置），
//! 客户端随后按入场请求取回这个位置。没有有效的在线位姿时整条拒绝，什么都不改。
//!
//! 与其他生命命令一致：先落交接日志再提交，被拒时把“未执行”封存在原操作号下，同号重放返回原回执，
//! 不会再次重生。回执 `revision` 是体征域的稳定修订，目标区块恒为原点区块，累计放置数不变。

use super::act_terrain::LocalTerrain;
use super::command::CommandReceipt;
use super::exec_life::settle;
use super::handoff::Ledger;
use super::presence::clear;
use super::spawn::find_spawn;
use super::state::AuthorityState;
use anyhow::{anyhow, ensure, Result};
use mw_journal::Handoff;
use mw_mod_diet::{DietDomain, DietStage, Intent as DietIntent, Op as DietOp};
use mw_mod_player::{Op as PlayerOp, PlayerStage, Pose, Respawn};
use mw_mod_terrain::TerrainRead;
use mw_mod_vitals::{Intent, Op, VitalsDomain, VitalsStage};
use mw_runtime::action::Domain;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::ChunkPos;

/// 核对通过、等待提交的重生。
struct Planned {
    vitals: VitalsStage,
    diet: DietStage,
    player: PlayerStage,
    feet: [f32; 3],
}

/// 已通过票据与会话准入的重生命令。拒绝时状态未变，结论封存为未执行。
pub(super) fn run_respawn(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    now: u64,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    let done = plan(st, ticket, player, now)
        .and_then(|p| commit(st, ticket, (player, op, now, digest), p));
    settle(st, who, now, done)
}

fn plan(st: &mut AuthorityState, ticket: &[u8; 32], player: PlayerId, now: u64) -> Result<Planned> {
    st.ensure_player(player, ticket, now)?;
    ensure!(
        st.vitals.rec(player.0).is_some_and(|r| r.is_dead()),
        "player is not dead"
    );
    let intent = Intent {
        player: player.0,
        expect_rev: None,
        op: Op::Respawn,
    };
    let checked = VitalsDomain::check(&st.vitals.state, &intent)
        .map_err(|r| anyhow!("respawn rejected: {r:?}"))?;
    let mut vitals = VitalsStage::default();
    VitalsDomain::apply(&st.vitals.state, &mut vitals, &checked.plan)
        .map_err(|r| anyhow!("respawn rejected: {r:?}"))?;
    let creative = st
        .players
        .state
        .core(player.0)
        .is_none_or(|c| c.mode == mw_mod_player::Mode::Creative);
    let refill = DietIntent {
        player: player.0,
        expect_rev: None,
        op: DietOp::Refill,
    };
    let view = st.diets.view(player.0, creative);
    let refill =
        DietDomain::check(&view, &refill).map_err(|r| anyhow!("refill rejected: {r:?}"))?;
    let mut diet = DietStage::default();
    DietDomain::apply(&view, &mut diet, &refill.plan)
        .map_err(|r| anyhow!("refill rejected: {r:?}"))?;
    let feet = respawn_feet(st, ticket, player)?;
    // 落点必须能写进在线位姿：没有有效位姿的玩家无法告诉别人和自己新位置。
    ensure!(
        st.player_position(player).is_some() && clear(st, ticket, feet, feet),
        "respawn point unavailable"
    );
    let core = st
        .players
        .state
        .core(player.0)
        .ok_or_else(|| anyhow!("player not present"))?;
    let pose = Pose {
        pos: feet.map(f64::from),
        ..core.pose
    };
    let player_stage = st.players.plan(player, PlayerOp::SetPose(pose), None)?;
    Ok(Planned {
        vitals,
        diet,
        player: player_stage,
        feet,
    })
}

/// 落点脚底位置：绑定的床还在就是床顶，否则出生点。
fn respawn_feet(st: &AuthorityState, ticket: &[u8; 32], player: PlayerId) -> Result<[f32; 3]> {
    let bound = st.players.state.core(player.0).and_then(|c| c.respawn);
    if let Some(Respawn {
        pos,
        bed: Some(bed),
    }) = bound
    {
        let feet = pos.map(|v| v as f32);
        if bed_stands(st, bed) && clear(st, ticket, feet, feet) {
            return Ok(feet);
        }
    }
    let at = find_spawn(st, ticket)?;
    Ok([at.x as f32 + 0.5, at.y as f32, at.z as f32 + 0.5])
}

/// `bed` 处现在是床：区块已载入且方块名是床。读不到一律当作没有。
pub(super) fn bed_stands(st: &AuthorityState, bed: [i32; 3]) -> bool {
    let Ok(snapshot) = st.terrain_snapshot() else {
        return false;
    };
    let terrain = LocalTerrain::gather(snapshot, &st.block_table, &st.chunk_revs, bed, bed);
    let block = terrain.block(bed);
    block.is_some()
        && (mw_sandbox::bed::names().any(|n| terrain.block_id(&n) == block)
            || mw_sandbox::opening::rest_spots().any(|name| terrain.block_id(name) == block))
}

fn commit(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    planned: Planned,
) -> Result<CommandReceipt> {
    let (player, _, _, _) = who;
    let Planned {
        vitals,
        diet,
        player: stage,
        feet,
    } = planned;
    let placements = st.terrain_snapshot().map_or(0, |t| t.placements);
    let expected = CommandReceipt {
        chunk: ChunkPos::new(0, 0, 0),
        revision: st.vitals.stable_rev(player.0) + 1,
        placements,
    };
    let mut parts = Vec::new();
    parts.extend(st.player_part(player, &stage));
    parts.push(st.vitals.part(player.0, &vitals, None));
    parts.extend(st.diets.part(player.0, &diet));
    st.log_parts(
        Ledger::Command,
        who,
        Handoff::None,
        parts,
        &expected.encode(),
    )?;
    // 日志已落：玩家、体征与饮食的提交对已核对的修订不可失败。
    let at = st.world.now_ms();
    st.players.commit_stage(stage, at);
    st.vitals.commit(player.0, vitals, None, at);
    st.diets.commit(diet, at);
    // 计划阶段已核对在线位姿与落点，同一线程上不会失败。
    let moved = st.teleport_player(player, ticket, feet);
    debug_assert!(moved, "presence moved during respawn");
    if let Some(combat) = st.combat.as_mut() {
        combat.player_revived(at, player);
    }
    Ok(expected)
}
