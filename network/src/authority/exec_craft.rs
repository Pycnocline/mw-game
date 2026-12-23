//! 取合成成品、清合成格、丢出与创造取物：经 `mw_actions::base::run_base` 核对，规则与单机同一份。
//!
//! 合成、清格与创造取物只改发令玩家自己的玩家域，提交与背包命令共用 `exec_inv::commit_player_stage`：
//! 先落交接日志再提交，回执的修订是玩家域修订加一（差量为空，例如没有东西可退的清格，则不变，仍算成功）。
//! 丢出在眼前生成掉落堆，世界里的唯一写者是掉落域，提交与拾取共用 `exec_act_commit::commit`，
//! 生成差量改写成掉落域的文本命令（见 `exec_throw`），要求发令玩家对自己脚下的区块有写权限。合成需要配方表：服务端按内容包物品目录构造，
//! 显式给定物品表而没有配方时一律拒绝。
//! 被拒时与其他命令一致：把“未执行”封存在原操作号下，同号重放仍被拒，不会再次合成或丢出。

use super::act_terrain::LocalTerrain;
use super::command::{AuthorityCommand, CommandReceipt};
use super::exec_act::Planned;
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, bail, Result};
use mw_actions::base::{run_base, BaseStages, BaseViews};
use mw_actions::{Action, InvOp, Outcome, Request};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{ChunkPos, CHUNK_SIZE};

/// 清合成格在 `mw_actions` 里是背包操作的这个种类（`mw_mod_player::InvKind::GridClear`）。
const GRID_CLEAR_KIND: u8 = 7;

/// 已通过票据与会话准入的合成、清格、丢出与创造取物命令。拒绝时状态未变，结论封存为未执行。
pub(super) fn run_craft_cmd(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    let craft_before = matches!(cmd, AuthorityCommand::Craft { .. })
        .then(|| {
            st.players
                .core(player)
                .map(|c| super::exec_xp::inv_counts(c.active(), st.players.registry()))
        })
        .flatten();
    let outcome = match plan(st, ticket, (player, op), cmd, now) {
        Ok(outcome) => outcome,
        Err(_) => return reject(st, who, now),
    };
    if !matches!(cmd, AuthorityCommand::Throw { .. }) {
        // 其余命令按操作表只触及玩家域；首次合成历练并入同一差量原子提交。
        let BaseStages {
            player: mut stage, ..
        } = outcome.stages;
        if let Some(before) = craft_before {
            super::exec_xp::merge_craft_xp(st, player, before, &mut stage);
        }
        return super::exec_inv::commit_player_stage(st, (player, op, now, digest), stage);
    }
    let planned = Planned {
        outcome,
        chunk: ChunkPos::new(0, 0, 0),
    };
    match super::exec_act_commit::commit(st, (player, op, now, digest), cmd, planned) {
        Ok(receipt) => {
            let saved = st
                .sessions
                .commit(player, op, receipt.encode().to_vec())
                .map_err(|_| anyhow!("session commit failed"));
            st.sessions.disconnected(player, now);
            saved?;
            Ok(receipt)
        }
        Err(_) => reject(st, who, now),
    }
}

fn reject(
    st: &mut AuthorityState,
    (player, op, digest): (PlayerId, OpId, Digest),
    now: u64,
) -> Result<CommandReceipt> {
    let saved = st.seal_not_executed(player, op, digest, now);
    st.sessions.disconnected(player, now);
    saved?;
    Err(crate::RequestError::Rejected.into())
}

fn plan(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    (player, op): (PlayerId, OpId),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<Outcome<BaseStages>> {
    let action = match *cmd {
        AuthorityCommand::Craft { dim, mode } => Action::Craft { dim, mode },
        AuthorityCommand::GridClear => Action::Inv(InvOp {
            kind: GRID_CLEAR_KIND,
            slot: 0,
            slot2: 0,
            button: 0,
        }),
        AuthorityCommand::Throw { from, count, aim } => Action::Throw { from, count, aim },
        AuthorityCommand::Palette { item, button } => Action::Palette { item, button },
        _ => bail!("not a craft command"),
    };
    st.ensure_player(player, ticket, now)?;
    let snap = st.players.snap(player, st.player_position(player));
    if matches!(action, Action::Throw { .. }) {
        // 掉落堆落在玩家眼前：附着空间内先换成外层位置再校验区块写权限，避免误查局部坐标。
        let feet = match st.aboard(player) {
            Some(aboard) => {
                let loc = mw_mod_drops::DropLocation::in_space(st.cur_dim.as_str(), aboard.space);
                let mm = super::drop_space::outer_pos_mm(
                    &st.decks,
                    st.cur_dim.as_str(),
                    &loc,
                    aboard.feet,
                    st.world.now_ms(),
                )
                .ok_or_else(|| anyhow!("space missing"))?;
                mm.map(|v| f64::from(v) / 1000.0)
            }
            None => mw_mod_player::PlayerRead::core(&snap, player.0)
                .map(|c| c.pose.pos)
                .ok_or_else(|| anyhow!("player missing"))?,
        };
        let [x, y, z] = feet.map(|v| (v.floor() as i32).div_euclid(CHUNK_SIZE));
        st.grants
            .can_edit(ticket, ChunkPos::new(x, y, z))
            .ok_or_else(|| anyhow!("chunk access denied"))?;
    }
    let terrain = LocalTerrain::gather(
        st.world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .ok_or_else(|| anyhow!("terrain unavailable"))?
            .1,
        &st.block_table,
        &st.chunk_revs,
        [0; 3],
        [-1; 3],
    );
    let boxes = st.chests.snap(&[]);
    let drops = super::exec_throw::SpawnView::new(st);
    let views = BaseViews {
        player: &snap,
        terrain: &terrain,
        containers: &boxes,
        drops: &drops,
        gate: &mw_runtime::action::OpenGate,
    };
    let req = Request {
        player: player.0,
        op: op.0,
        now_ms: st.world.now_ms(),
        seq: op.0,
        action,
        expect: Vec::new(),
    };
    run_base(&views, &req).map_err(|r| anyhow!("rejected: {r:?}"))
}
