//! 在载具或大环上挖一格、放一格。载具可以站在甲板上或旁边的地上改，大环得站在上面。
//!
//! 触达、视线、工具、掉落入包和扣料都走和地面同一份基础规则（`run_base`），只是把那里自己的格子
//! 当成地形、把人换到那里的坐标里。人在地上时，地形另外再挡一次视线。方块和背包的变化写进同一条日志。

use super::act_terrain::LocalTerrain;
use super::command::{AuthorityCommand, CommandReceipt};
use super::decks::{carries, editable_in, ensure_placeable, near_in};
use super::exec_blocks::inside;
use super::exec_deck_sight::{beside, explain, ground, in_sight};
use super::state::AuthorityState;
use anyhow::{bail, ensure, Context, Result};
use mw_actions::base::{run_base, BaseViews};
use mw_actions::{Action, Request, BREAK_NO_DROP};
use mw_fleet::{pocket, DeckEdit, Outcome};
use mw_mod_terrain::TerrainRead;
use mw_session::{Digest, OpId, PlayerId};
use mw_space_store::{Space, SpaceKey};
use mw_world::{can_stand, BlockId, BlockPos, BlockRegistry, AIR};

/// 人离被点的格子各方向最多几格，再远不用抄方块就能拒绝。
const FAR: i32 = 12;
/// 抄方块时在人和目标四周多留几格。
const MARGIN: i32 = 2;
/// 点的是占好几格的整机时多留几格，整台都要抄进来。
const BODY: i32 = 12;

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
    st.decks.ready(&st.block_names)?;
    let aboard = st.aboard(player).filter(|a| a.space == space);
    let ring = st.decks.ring(key).is_some();
    let world = st.player_position(player).context("player missing")?;
    let feet = match aboard {
        Some(a) => a.feet,
        None if ring => bail!("要站在上面才能改它"),
        None => beside(st, key, world)?,
    };
    let pos = if ring {
        near_in(st.decks.ring(key).context("没有这座环")?.1, pos, feet)
    } else {
        pos
    };
    let foot = feet.map(|v| v.floor() as i32);
    let close = (0..3).all(|i| foot[i].abs_diff(pos[i]) <= FAR as u32);
    ensure!(close, "太远了");
    let mid = pos.map(|v| f64::from(v) + 0.5);
    let spot = if ring {
        st.decks.ring_point(key, mid, st.world.now_ms())
    } else {
        st.decks.craft_point(key, mid)
    };
    let spot = spot.context("没有这辆载具")?;
    let chunk = BlockPos::new(spot[0], spot[1], spot[2]).chunk();
    ensure!(st.grants.may_edit(player, chunk), "这里不许改动");

    if aboard.is_none() {
        in_sight(st, world, spot)?;
    }
    let solids = st.deck_blocks()?;
    let cells = match st.decks.ring(key) {
        Some((_, space)) => space,
        None => st.decks.craft(key).context("没有这辆载具")?.1,
    };
    let block = cells.get(BlockPos::new(pos[0], pos[1], pos[2]));
    let margin = if solids.body(block).is_some() {
        BODY
    } else {
        MARGIN
    };
    let lo = [0, 1, 2].map(|i| pos[i].min(foot[i]) - margin);
    let hi = [0, 1, 2].map(|i| pos[i].max(foot[i] + 2) + margin);
    let terrain = LocalTerrain::of_space(cells, &st.block_table, lo, hi);
    ensure!(put.is_none() || face < BREAK_NO_DROP, "点的面不对");
    let snap = st.players.snap(player, Some(feet));
    let rules = st.place_rules();
    // 里面的东西记在口袋坐标，给规则看时换成格子坐标，改完再换回去。
    let wrap = cells.wrap();
    let pouch = |[x, y, z]: [i32; 3]| {
        let at = BlockPos::new(x, y, z);
        let at = pocket(key, wrap.map_or(at, |w| w.fold(at)));
        [at.x, at.y, at.z]
    };
    let boxes = st.chests.snap_as(pouch(pos), pos, st.world.now_ms());
    let drops = super::exec_throw::SpawnView::new(st);
    let views = BaseViews {
        player: &snap,
        terrain: &terrain,
        containers: &boxes,
        drops: &drops,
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
    // 整机的其余各格也要拆掉，接不住东西。
    let left = |p: BlockPos| stages.terrain.iter().all(|(at, _)| at != [p.x, p.y, p.z]);
    let solid = |p, b| st.block_table.is_solid(b) && left(p);
    let caught = || mw_fleet::catches(cells, BlockPos::new(pos[0], pos[1], pos[2]), solid);
    let inside = ring || aboard.is_some() && caught();
    let outside = (!inside).then_some(spot);
    let drops_payload = super::exec_deck_drops::build_payload(st, space, outside, &stages.drops)?;
    let mut boxes = stages.containers.shifted(pouch);
    let sets: Vec<_> = stages.terrain.iter().collect();
    let spots = sets.iter().map(|(p, _)| BlockPos::new(p[0], p[1], p[2]));
    let spots: Vec<_> = spots.collect();
    let (Some(&at), Some(&(_, block))) = (spots.first(), sets.first()) else {
        bail!("这种方块还不能在这上面改");
    };
    ensure!(
        sets.len() == 1 || put.is_none() && !ring,
        "占好几格的整机要先停车再放"
    );
    ensure!(
        !ring || st.decks.ring(key).is_some_and(|(_, s)| editable_in(s, at)),
        "环的边缘和骨架不能改"
    );
    if put.is_some() {
        st.gate_charges(player, &sets)?;
        if ring {
            check_ring_put(st, key, at, block)?;
        } else {
            check_put(st, key, at, block, (player, feet))?;
        }
        let new = [(pouch([at.x, at.y, at.z]), block)];
        st.chests.create_placed(&st.block_table, &new, &mut boxes)?;
    }
    let old_block = super::exec_deck_drops::read_old_block(st, key, at, ring);
    let out = if ring {
        let blocks = st.deck_blocks()?;
        st.decks.set_on_ring(key, at, block, &*blocks)?;
        Outcome::default()
    } else {
        let mut out = Outcome::default();
        // 整机从占位格拆起，主格最后；拆到一半就没了的那辆不用再拆。
        for &at in spots.iter().rev() {
            if put.is_none() && st.decks.craft(key).is_none_or(|(_, s)| s.get(at) == AIR) {
                continue;
            }
            let more = change(st, key, at, block)?;
            out.lost.extend(more.lost);
            out.split.extend(more.split);
        }
        out
    };
    let mut held = Vec::new();
    if put.is_none() && !ring {
        held = st.works_dug(key, spots.iter().copied(), world)?;
    }
    let broken = st.works_after(&out)?;
    let (rest, mut spilt) = st.cargo_after(&out);
    spilt.extend(broken);
    boxes.absorb(rest);
    let receipt = super::exec_fleet::receipt(st, spot);
    let bag = st.player_part(player, &stages.player);
    let parts = bag.into_iter().chain(st.chest_part(&boxes)).collect();
    let encoded = receipt.encode();
    super::exec_deck_drops::commit_with_drops(
        st,
        (who, &encoded),
        parts,
        drops_payload,
        key,
        at,
        old_block,
        ring,
    )?;
    let now_ms = st.world.now_ms();
    st.players.commit_stage(stages.player, now_ms);
    st.chests.commit(boxes, now_ms);
    st.spill(&out.lost)?;
    match outside {
        Some(_) => spilt.extend(held),
        None => st.spill_aboard(key, at, held)?,
    }
    st.spill_cargo(spilt)?;
    Ok(receipt)
}

/// 能不能把 `block` 放在大环的 `at`：不收要后台运转的方块，不能压着人，下面要站得住。
fn check_ring_put(
    st: &mut AuthorityState,
    key: SpaceKey,
    at: BlockPos,
    block: BlockId,
) -> Result<()> {
    let blocks = st.deck_blocks()?;
    let (_, space) = st.decks.ring(key).context("没有这座环")?;
    ensure_placeable(space, at)?;
    let cargo = st.block_table.spec(block).is_some_and(|s| carries(&s));
    let fits = cargo || st.block_table.ring_takes(block);
    ensure!(fits, "这种方块还不能放在环上");
    ensure!(can_stand(space, &*blocks, at, block), "这里放不稳");
    let crowded = st.riders(key.0).into_iter().any(|(who, feet)| {
        let [x, y, z] = near_in(space, [at.x, at.y, at.z], feet);
        inside(&[(who, feet)], BlockPos::new(x, y, z)) > 0
    });
    ensure!(!blocks.is_solid(block) || !crowded, "有人站在这里");
    Ok(())
}

/// 能不能把 `block` 放在载具的 `at`：占好几格的整机不行，不能压着人，下面要站得住。
fn check_put(
    st: &mut AuthorityState,
    key: SpaceKey,
    at: BlockPos,
    block: BlockId,
    me: (PlayerId, [f32; 3]),
) -> Result<()> {
    let blocks = st.deck_blocks()?;
    let (yard, spaces) = st.decks.parts().context("fleet missing")?;
    let fits = yard.catalog.cell(block).is_some() && blocks.body(block).is_none();
    ensure!(fits, "这种方块还不能放在车上");
    let space = spaces.get(key).context("没有这辆载具")?;
    ensure!(can_stand(space, &*blocks, at, block), "这里放不稳");
    if blocks.is_solid(block) {
        let mut near = st.riders(key.0);
        near.push(me);
        ensure!(inside(&near, at) == 0, "有人站在这里");
    }
    // 新的一格不能埋进地里。
    let mid = [at.x, at.y, at.z].map(|v| f64::from(v) + 0.5);
    let spot = st.decks.craft_point(key, mid).context("没有这辆载具")?;
    ensure!(!ground(st, spot, spot)?.solid(spot), "这里是地面");
    Ok(())
}

/// 改一格并让物理跟上。改不了时原样放回并报错。返回因此碎掉、断开的部分。
fn change(st: &mut AuthorityState, key: SpaceKey, at: BlockPos, block: BlockId) -> Result<Outcome> {
    let blocks = st.deck_blocks()?;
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
