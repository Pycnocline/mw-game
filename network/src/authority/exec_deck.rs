//! 站在载具或大环上挖一格、放一格。
//!
//! 触达、视线、工具、掉落入包和扣料都走和地面同一份基础规则（`run_base`），只是把那里自己的格子
//! 当成地形、把人在那里的坐标当成位置。方块和背包的变化写进同一条日志。

use super::act_terrain::LocalTerrain;
use super::act_views::DropsSnap;
use super::command::{AuthorityCommand, CommandReceipt};
use super::decks::{carries, editable, near};
use super::exec_blocks::inside;
use super::state::AuthorityState;
use super::terrain::bulk::ChunkEdits;
use anyhow::{anyhow, bail, ensure, Context, Result};
use mw_actions::base::{run_base, BaseViews};
use mw_actions::{Action, Request, BREAK_NO_DROP};
use mw_fleet::{pocket, DeckEdit, Outcome};
use mw_runtime::action::Reject;
use mw_session::{Digest, OpId, PlayerId};
use mw_space_store::{Space, SpaceKey};
use mw_world::{can_stand, BlockId, BlockPos, BlockRegistry, AIR};

/// 人离被点的格子各方向最多几格，再远不用抄方块就能拒绝。
const FAR: i32 = 12;
/// 抄方块时在人和目标四周多留几格。
const MARGIN: i32 = 2;

pub(super) fn run_deck(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let done = apply(st, ticket, who, cmd, now);
    if let Err(e) = &done {
        st.decks.tell(who.0, e.to_string());
    }
    super::exec_life::settle(st, who, now, done)
}

/// 基础规则的拒绝换成给玩家看的话。
fn explain(why: Reject) -> anyhow::Error {
    match why {
        Reject::NoSpace { .. } => anyhow!("背包满了，先腾个位置"),
        Reject::OutOfReach => anyhow!("太远了"),
        Reject::NoLineOfSight => anyhow!("被挡住了"),
        Reject::WrongTool => anyhow!("这件工具挖不动"),
        other => anyhow!("{other}"),
    }
}

fn apply(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let AuthorityCommand::Deck(DeckEdit {
        space,
        pos,
        face,
        put,
    }) = *cmd
    else {
        bail!("not a deck command");
    };
    let (player, op, _) = who;
    st.ensure_player(player, ticket, now)?;
    let key = SpaceKey(space);
    let aboard = st.aboard(player).filter(|a| a.space == space);
    let feet = aboard.context("要站在上面才能改它")?.feet;
    let ring = st.decks.ring(key).is_some();
    let pos = if ring { near(pos, feet) } else { pos };
    let foot = feet.map(|v| v.floor() as i32);
    let close = (0..3).all(|i| foot[i].abs_diff(pos[i]) <= FAR as u32);
    ensure!(close, "太远了");
    let mid = pos.map(|v| f64::from(v) + 0.5);
    let spot = if ring {
        st.decks.ring_point(key, mid, st.world.now_ms())
    } else {
        st.decks.ready(&st.block_names)?;
        st.decks.craft_point(key, mid)
    };
    let spot = spot.context("没有这辆载具")?;
    let chunk = BlockPos::new(spot[0], spot[1], spot[2]).chunk();
    ensure!(st.grants.may_edit(player, chunk), "这里不许改动");

    let cells = match st.decks.ring(key) {
        Some((_, space)) => space,
        None => st.decks.craft(key).context("没有这辆载具")?.1,
    };
    let lo = [0, 1, 2].map(|i| pos[i].min(foot[i]) - MARGIN);
    let hi = [0, 1, 2].map(|i| pos[i].max(foot[i] + 2) + MARGIN);
    let terrain = LocalTerrain::of_space(cells, &st.block_table, lo, hi);
    ensure!(put.is_none() || face < BREAK_NO_DROP, "点的面不对");
    let snap = st.players.snap(player, Some(feet));
    let rules = st.place_rules();
    // 里面的东西记在口袋坐标，给规则看时换成格子坐标，改完再换回去。
    let pouch = |p: [i32; 3]| {
        let at = pocket(key, BlockPos::new(p[0], p[1], p[2]));
        [at.x, at.y, at.z]
    };
    let boxes = st.chests.snap_as(pouch(pos), pos, st.world.now_ms());
    let views = BaseViews {
        player: &snap,
        terrain: &terrain,
        containers: &boxes,
        drops: &DropsSnap::new(None, 0),
        gate: &rules.as_ref(),
    };
    let action = match put {
        None => Action::Break { pos, face },
        Some((hand, look)) => Action::UseBlock {
            pos,
            face,
            hand,
            look,
        },
    };
    let req = Request {
        player: player.0,
        op: op.0,
        now_ms: st.world.now_ms(),
        seq: op.0,
        action,
        expect: Vec::new(),
    };
    let stages = run_base(&views, &req).map_err(explain)?.stages;
    let mut boxes = stages.containers.shifted(pouch);
    let sets: Vec<_> = stages.terrain.iter().collect();
    let [(at, block)] = sets[..] else {
        bail!("这种方块还不能在这上面改");
    };
    let at = BlockPos::new(at[0], at[1], at[2]);
    ensure!(!ring || editable(at), "环的边缘和骨架不能改");
    if put.is_some() {
        st.gate_charges(player, &sets)?;
        check_put(st, key, at, block)?;
        ensure!(!crowded(st, key, at, block)?, "有人站在这里");
        let new = [(pouch([at.x, at.y, at.z]), block)];
        st.chests.create_placed(&st.block_table, &new, &mut boxes)?;
    }
    let out = if ring {
        let blocks = st.physics_blocks()?;
        st.decks.set_on_ring(key, at, block, &*blocks)?;
        Outcome::default()
    } else {
        change(st, key, at, block)?
    };
    let (rest, spilt) = st.cargo_after(&out);
    boxes.absorb(rest);
    let receipt = super::exec_fleet::receipt(st, spot);
    let bag = st.player_part(player, &stages.player);
    let parts = bag.into_iter().chain(st.chest_part(&boxes)).collect();
    st.commit_decks(Some((who, &receipt.encode())), &ChunkEdits::new(), parts)?;
    let now_ms = st.world.now_ms();
    st.players.commit_stage(stages.player, now_ms);
    st.chests.commit(boxes, now_ms);
    st.spill(&out.lost)?;
    st.spill_cargo(spilt)?;
    Ok(receipt)
}

/// 放下实心方块会不会压着人。
fn crowded(st: &mut AuthorityState, key: SpaceKey, at: BlockPos, block: BlockId) -> Result<bool> {
    if !st.physics_blocks()?.is_solid(block) {
        return Ok(false);
    }
    let ring = st.decks.ring(key).is_some();
    let riders = st.riders(key.0);
    Ok(riders.into_iter().any(|(who, feet)| {
        let at = if ring {
            let [x, y, z] = near([at.x, at.y, at.z], feet);
            BlockPos::new(x, y, z)
        } else {
            at
        };
        inside(&[(who, feet)], at) > 0
    }))
}

/// 能不能把 `block` 放在 `at`：不收要后台运转的方块，下面要站得住。
fn check_put(st: &mut AuthorityState, key: SpaceKey, at: BlockPos, block: BlockId) -> Result<()> {
    let blocks = st.physics_blocks()?;
    if let Some((_, space)) = st.decks.ring(key) {
        ensure!(st.block_table.ring_takes(block), "这种方块还不能放在环上");
        ensure!(can_stand(space, &*blocks, at, block), "这里放不稳");
        return Ok(());
    }
    let usable = blocks.def(block).is_some_and(|d| d.usable);
    let cargo = st.block_table.spec(block).is_some_and(|s| carries(&s));
    let (yard, spaces) = st.decks.parts().context("fleet missing")?;
    let fits =
        yard.catalog.cell(block).is_some() && (!usable || yard.catalog.is_core(block) || cargo);
    ensure!(fits, "这种方块还不能放在车上");
    let space = spaces.get(key).context("没有这辆载具")?;
    ensure!(can_stand(space, &*blocks, at, block), "这里放不稳");
    Ok(())
}

/// 改一格并让物理跟上。改不了时原样放回并报错。返回因此碎掉、断开的部分。
fn change(st: &mut AuthorityState, key: SpaceKey, at: BlockPos, block: BlockId) -> Result<Outcome> {
    let blocks = st.physics_blocks()?;
    let (yard, spaces) = st.decks.parts().context("fleet missing")?;
    let space = spaces.get_mut(key).context("没有这辆载具")?;
    let old = space.set(at, block).context("超出载具的范围")?;
    let Some(mut out) = yard.fleet.edited(spaces, &yard.catalog, key, at) else {
        if let Some(space) = spaces.get_mut(key) {
            space.set(at, old);
        }
        bail!("载具太大了，或者周围还没加载好");
    };
    // 没了支撑的花草跟着消失。
    let above = at.offset([0, 1, 0]);
    let top = spaces.get(key).map_or(AIR, |s| s.get(above));
    let stands = |s: &Space| top == AIR || can_stand(s, &*blocks, above, top);
    if let Some(space) = spaces.get_mut(key).filter(|s| !stands(s)) {
        space.set(above, AIR);
        if let Some(more) = yard.fleet.edited(spaces, &yard.catalog, key, above) {
            out.lost.extend(more.lost);
            out.split.extend(more.split);
        }
    }
    yard.drivers.retain(|k, _| yard.fleet.core(*k).is_some());
    Ok(out)
}
