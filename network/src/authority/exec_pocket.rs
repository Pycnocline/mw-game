//! 打开载具和大环上的箱子和熔炉，往里放、往外拿。
//!
//! 命令里的坐标是口袋坐标（`mw_fleet::pocket`），不在任何区块里，所以区块权限换成
//! 那一格此刻所在的区块，触达按人和那一格的距离核对。

use super::act_terrain::LocalTerrain;
use super::act_views::DropsSnap;
use super::command::{AuthorityCommand, CommandReceipt};
use super::decks::near_in;
use super::exec_act::Planned;
use super::state::AuthorityState;
use anyhow::{bail, ensure, Context, Result};
use mw_actions::base::{run_base, BaseViews};
use mw_actions::{Action, ContainerOp, Request};
use mw_mod_containers::CONTAINERS_ID;
use mw_runtime::action::{OpenGate, Pin, Scope, ScopeKey};
use mw_session::{Digest, OpId, PlayerId};
use mw_space_store::SpaceKey;
use mw_world::{BlockPos, ChunkPos};

/// 物品搬运的操作编号到这里为止；再往后是锁和弃置，载具上没有。
const LAST_MOVE: u8 = 5;
/// 窗口开着时车在动，两边看到的位置差一点，多给几格。
const SLACK: f64 = 3.0;

/// `player` 够不够得着口袋 `at`。够得着时给出那一格的格子坐标和人在格子坐标里的脚底。
///
/// 大环上的格子按离人最近的那种写法给出，可能不在一圈以内。
pub(super) fn within(
    st: &AuthorityState,
    player: PlayerId,
    at: [i32; 3],
) -> Result<([i32; 3], [f32; 3])> {
    let (key, cell) = st.decks.pocket_cell(at).context("箱子不在了")?;
    if st.decks.ring(key).is_some() {
        return on_ring(st, player, key, cell);
    }
    let spot = st.decks.pocket_point(at).context("箱子不在了")?;
    let feet = st.player_position(player).context("player missing")?;
    let eye = [feet[0], feet[1] + 1.62, feet[2]].map(f64::from);
    let far = (0..3).map(|i| (eye[i] - spot[i]).powi(2)).sum::<f64>();
    let limit = f64::from(mw_actions::reach::block_reach()) + SLACK;
    ensure!(far.sqrt() <= limit, "太远了");
    let ground = spot.map(|v| v.floor() as i32);
    let chunk = super::command::chunk_of_block(&ground);
    ensure!(st.grants.may_edit(player, chunk), "这里不许改动");
    let inner = st.decks.point_in(key, feet.map(f64::from));
    let inner = inner.context("箱子不在了")?.map(|v| v as f32);
    Ok(([cell.x, cell.y, cell.z], inner))
}

/// [`within`] 在大环上的情形：人得站在同一座环上，距离在环的格子里量。
fn on_ring(
    st: &AuthorityState,
    player: PlayerId,
    key: SpaceKey,
    cell: BlockPos,
) -> Result<([i32; 3], [f32; 3])> {
    let aboard = st.aboard(player).filter(|a| a.space == key.0);
    let feet = aboard.context("要站在上面才能打开")?.feet;
    let space = st.decks.ring(key).context("箱子不在了")?.1;
    let cell = near_in(space, [cell.x, cell.y, cell.z], feet);
    let mid = cell.map(|v| f64::from(v) + 0.5);
    let eye = [feet[0], feet[1] + 1.62, feet[2]].map(f64::from);
    let far = (0..3).map(|i| (eye[i] - mid[i]).powi(2)).sum::<f64>();
    let limit = f64::from(mw_actions::reach::block_reach()) + SLACK;
    ensure!(far.sqrt() <= limit, "太远了");
    let spot = st.decks.ring_point(key, mid, st.world.now_ms());
    let chunk = super::command::chunk_of_block(&spot.context("箱子不在了")?);
    ensure!(st.grants.may_edit(player, chunk), "这里不许改动");
    Ok((cell, feet))
}

/// 和地上的箱子同一份规则，只是在载具坐标里核对。
pub(super) fn run_pocket(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
) -> Result<CommandReceipt> {
    let AuthorityCommand::Container {
        pos: at,
        kind,
        slot,
        count,
        expect_rev,
    } = *cmd
    else {
        bail!("not a container command");
    };
    let (player, op, now, _) = who;
    st.ensure_player(player, ticket, now)?;
    ensure!(kind <= LAST_MOVE, "载具上的容器不能上锁");
    let (cell, feet) = within(st, player, at)?;
    let (key, _) = st.decks.pocket_cell(at).context("箱子不在了")?;
    let space = match st.decks.ring(key) {
        Some((_, space)) => space,
        None => st.decks.craft(key).context("没有这辆载具")?.1,
    };
    let terrain = LocalTerrain::of_space(space, &st.block_table, cell, cell);
    let snap = st.players.snap(player, Some(closer(feet, cell)));
    let now_ms = st.world.now_ms();
    let boxes = st.chests.snap_as(at, cell, now_ms);
    let views = BaseViews {
        player: &snap,
        terrain: &terrain,
        containers: &boxes,
        drops: &DropsSnap::new(None, 0),
        gate: &OpenGate,
    };
    let expect = (expect_rev != 0).then_some(Pin {
        scope: Scope {
            domain: CONTAINERS_ID,
            key: ScopeKey::Block(cell),
        },
        rev: expect_rev,
    });
    let req = Request {
        player: player.0,
        op: op.0,
        now_ms,
        seq: op.0,
        action: Action::Container {
            pos: cell,
            op: ContainerOp { kind, slot, count },
        },
        expect: expect.into_iter().collect(),
    };
    let done = run_base(&views, &req);
    let mut outcome = done.map_err(|r| anyhow::anyhow!("rejected: {r:?}"))?;
    let boxes = std::mem::take(&mut outcome.stages.containers);
    outcome.stages.containers = boxes.shifted(|_| at);
    let chunk: ChunkPos = cmd.chunk_pos();
    super::exec_act_commit::commit(st, who, cmd, Planned { outcome, chunk })
}

/// 触达已经按放宽的距离核对过，规则里按严格距离再查一次；差得不多时把人往箱子挪近一点。
fn closer(feet: [f32; 3], home: [i32; 3]) -> [f32; 3] {
    let to = [
        home[0] as f32 + 0.5,
        home[1] as f32 - 1.0,
        home[2] as f32 + 0.5,
    ];
    let way: [f32; 3] = std::array::from_fn(|i| to[i] - feet[i]);
    let far = way.iter().map(|v| v * v).sum::<f32>().sqrt();
    let limit = mw_actions::reach::block_reach() - 1.0;
    let skip = ((far - limit) / far.max(1.0)).clamp(0.0, 1.0);
    std::array::from_fn(|i| feet[i] + way[i] * skip)
}
