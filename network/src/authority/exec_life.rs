//! 进食、开门与睡觉的执行与提交：经 `run_life` 核对，先落交接日志，再提交世界里的唯一写者
//! （开门的地形），最后提交玩家、饮食与环境。
//!
//! 被拒时与其他命令一致：把“未执行”封存在原操作号下，同号重放仍被拒，不会再次进食、开门或睡觉。
//! 回执沿用 28 字节 [`CommandReceipt`]，在提交前就能确定，写进日志，重放后与崩溃前一致：
//! 开门是地形修订加一与累计放置数（上下两格各算一次）；进食是饮食域的稳定修订加一；
//! 睡觉是玩家域的稳定修订加一（重生点绑定总会生效，跳没跳夜由环境域另记，见下）。
//! 环境域没有跨重启稳定的修订（每刻推进，管理命令改时间也不进日志），睡觉跳夜在日志里以“太阳偏移”
//! 作修订：重放时当前偏移等于提交后值就算已含，其余一律重做（绝对写入）。崩溃会让模拟时钟回到
//! 上次存档，所以重做后的相位只保证落在当时算出的日出偏移上，不保证与崩溃前同一毫秒。

use super::command::{chunk_of_block, AuthorityCommand, CommandReceipt};
use super::handoff::Ledger;
use super::handoff_hook::Part;
use super::life_plan::Planned;
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, bail, Result};
use mw_actions::base::BaseStages;
use mw_actions::life::LifeStages;
use mw_journal::Handoff;
use mw_mod_environment::EnvironmentStage;
use mw_runtime::action::Stage;
use mw_runtime::RawCmd;
use mw_session::{Digest, OpId, PlayerId};

/// 交接日志里的环境域名。
pub(super) const ENV_JOURNAL_DOMAIN: &str = "authority-environment";

/// 已通过票据与会话准入的进食、开门与睡觉命令。拒绝时状态未变，结论封存为未执行。
pub(super) fn run_life_cmd(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    let done = st
        .plan_life(ticket, (player, op), cmd)
        .and_then(|p| commit(st, (player, op, now, digest), cmd, p));
    settle(st, who, now, done)
}

/// 命令有了结论：成功就把回执写进会话，失败就封存为未执行。两种情况都释放会话占用。
pub(super) fn settle(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, Digest),
    now: u64,
    done: Result<CommandReceipt>,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    match done {
        Ok(receipt) => {
            let saved = st
                .sessions
                .commit(player, op, receipt.encode().to_vec())
                .map_err(|_| anyhow!("session commit failed"));
            st.sessions.disconnected(player, now);
            saved?;
            Ok(receipt)
        }
        Err(_) => {
            let saved = st.seal_not_executed(player, op, digest, now);
            st.sessions.disconnected(player, now);
            saved?;
            Err(crate::RequestError::Rejected.into())
        }
    }
}

fn commit(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
    planned: Planned,
) -> Result<CommandReceipt> {
    let (player, op, now, _) = who;
    let Planned { out, chunk } = planned;
    let LifeStages {
        base,
        vitals,
        diet,
        env,
    } = out.stages;
    let BaseStages {
        player: player_stage,
        terrain,
        containers,
        drops,
    } = base;
    if !Stage::is_empty(&vitals) || !Stage::is_empty(&containers) || !Stage::is_empty(&drops) {
        bail!("unsupported stage combination");
    }
    // 回执首字节是操作表给的类别，与命令一一对应。
    let head = match cmd {
        AuthorityCommand::Door { .. } => 11,
        AuthorityCommand::Sleep { .. } => 12,
        _ => 14,
    };
    if out.output.first() != Some(&head) || out.handoff.is_some() {
        bail!("unexpected life receipt");
    }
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
    let world_write = (!lines.is_empty()).then(|| lines.join("\n").into_bytes());
    let placed = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .map_or(0, |(_, t)| t.placements);
    let (revision, placements) = match cmd {
        AuthorityCommand::Door { .. } => (
            st.world.revision(TERRAIN_ID).unwrap_or(0) + 1,
            placed + lines.len() as u64,
        ),
        AuthorityCommand::Sleep { .. } => (st.players.stable_rev(player) + 1, placed),
        _ => (st.diets.stable_rev(player.0) + 1, placed),
    };
    let expected = CommandReceipt {
        chunk,
        revision,
        placements,
    };
    let mut parts: Vec<Part> = Vec::new();
    parts.extend(st.player_part(player, &player_stage));
    parts.extend(st.diets.part(player.0, &diet));
    parts.extend(env_part(st, &env));
    if let Some(payload) = &world_write {
        parts.push(st.world_part(TERRAIN_ID, (player.0, op.0), payload));
    }
    let logged = st.log_parts(
        Ledger::Command,
        who,
        Handoff::None,
        parts,
        &expected.encode(),
    )?;
    if let Some(payload) = world_write {
        let expected_revision = st.world.revision(TERRAIN_ID).unwrap_or(0);
        let sent = st.world.submit(RawCmd {
            target: TERRAIN_ID.into(),
            player: player.0,
            op: op.0,
            expected_revision,
            payload,
        });
        if let Err(e) = sent {
            st.void_logged(logged, player, op, now);
            bail!("submit failed: {e:?}");
        }
    }
    // 世界写者已成功；玩家、饮食与环境的提交对已核对的修订不可失败。
    let at = st.world.now_ms();
    st.players.commit_stage(player_stage, at);
    st.diets.commit(diet, at);
    if !Stage::is_empty(&env) {
        mw_mod_environment::commit(st.wildlife.environment_state_mut(), &env);
        st.wildlife.refresh_environment();
    }
    for (p, _) in terrain.iter() {
        st.mark_chunk_dirty(chunk_of_block(&p));
    }
    if let AuthorityCommand::Sleep { bed } = *cmd {
        st.note_sleep(player, bed, !Stage::is_empty(&env));
    }
    if matches!(cmd, AuthorityCommand::Eat { .. }) {
        st.diets.mark_ate(player.0, st.world.now_ms());
    }
    Ok(expected)
}

/// 环境差量的日志部分：修订取太阳偏移（补码按 `u64` 存），提交前后相同则没有。
fn env_part(st: &mut AuthorityState, stage: &EnvironmentStage) -> Option<Part> {
    let post = stage.solar_offset_ms?;
    let pre = st.wildlife.environment_state_mut().env().solar_offset_ms();
    (pre != post).then(|| Part {
        name: ENV_JOURNAL_DOMAIN.to_owned(),
        pre: pre as u64,
        post: post as u64,
        stage: Stage::encode(stage),
    })
}
