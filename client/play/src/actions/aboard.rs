//! 载具和大环上的箱子和熔炉：规则与地上的相同，只是触达距离按那里的格子坐标核对。
use super::bridge::{open_boxes, sync_box};
use super::run::Done;
use super::snapshot::{SpecTable, TerrainSnap};
use super::writer::WorldWriter;
use super::{Action, LOCAL_PLAYER};
use crate::pockets::pocketed;
use crate::production::{Frame, PlayState};
use mw_actions::base::{commit, run_base, BaseHosts, BaseViews};
use mw_actions::{ContainerOp, Request};
use mw_mod_player::PlayersState;
use mw_runtime::action::Reject;
use mw_world::BlockPos;
use std::sync::Arc;

/// 物品搬运的操作编号到这里为止；再往后是锁和弃置，载具上没有。
const LAST_MOVE: u8 = 5;

/// 口袋坐标上的容器操作；普通坐标返回 `None`，由调用方按地上的办法做。
pub(super) fn exec(
    p: &mut PlayState,
    f: &mut Frame<'_>,
    players: &mut PlayersState,
    specs: &Arc<SpecTable>,
    action: Action,
    (seq, now_ms): (u64, u64),
) -> Option<Result<Done, Reject>> {
    if let Action::Pickup { drop_id } = action {
        return pickup(p, f, players, specs, drop_id, (seq, now_ms));
    }
    let Action::Container { pos, op } = action else {
        return None;
    };
    let at = BlockPos::new(pos[0], pos[1], pos[2]);
    let (key, cell) = pocketed(at)?;
    let eye = f.decks.iter().find(|d| d.key == key).map(|d| d.near(cell));
    Some(match eye {
        Some(eye) if op.kind <= LAST_MOVE => {
            let real = stand(players, eye, now_ms);
            let done = exchange(p, f, players, specs, (at, cell, op), (seq, now_ms));
            if let Some(real) = real {
                stand(players, real, now_ms);
            }
            done
        }
        Some(_) => Err(Reject::Invalid("载具上的容器不能上锁")),
        None => Err(Reject::Missing),
    })
}

/// 附着空间里的掉落：按那里的局部坐标核对触达后入包；地上的掉落返回 `None`。
fn pickup(
    p: &mut PlayState,
    f: &mut Frame<'_>,
    players: &mut PlayersState,
    specs: &Arc<SpecTable>,
    drop_id: u64,
    (seq, now_ms): (u64, u64),
) -> Option<Result<Done, Reject>> {
    let at = p.base.loose.all().location_of(drop_id);
    if at.is_overworld() {
        return None;
    }
    let Some(eye) = f
        .rider
        .as_ref()
        .filter(|r| r.0.same_space(&at))
        .map(|r| r.1)
    else {
        return Some(Err(Reject::Missing));
    };
    let action = Action::Pickup { drop_id };
    let request = Request {
        player: LOCAL_PLAYER,
        op: p.actions.next_op + 1,
        now_ms,
        seq,
        action,
        expect: Vec::new(),
    };
    let real = stand(players, eye.as_dvec3().to_array(), now_ms);
    let mut boxes = mw_mod_containers::Containers::new(p.base.items.clone());
    let snap = TerrainSnap::empty(specs.clone());
    let views = BaseViews {
        player: &*players,
        terrain: &snap,
        containers: &boxes,
        drops: p.base.loose.all(),
        gate: &mw_runtime::action::OpenGate,
    };
    let done = run_base(&views, &request).map(|done| {
        let mut writer = WorldWriter {
            world: f.streamer.world_mut(),
            reg: f.registry,
            refused: 0,
        };
        let mut hosts = BaseHosts {
            players: &mut *players,
            terrain_store: &mut writer,
            terrain: &mut p.actions.terrain,
            containers: &mut boxes,
            drops: p.base.loose.drops_mut(),
        };
        commit(done.stages, action.kind(), &mut hosts, now_ms);
        (done.output, done.handoff)
    });
    if let Some(real) = real {
        stand(players, real, now_ms);
    }
    Some(done)
}

/// 把玩家的脚底位置换成 `feet`，返回原来的。
fn stand(players: &mut PlayersState, feet: [f64; 3], now_ms: u64) -> Option<[f64; 3]> {
    let mut core = players.core(LOCAL_PLAYER)?.clone();
    let was = std::mem::replace(&mut core.pose.pos, feet);
    players.insert(LOCAL_PLAYER, core, now_ms);
    Some(was)
}

fn exchange(
    p: &mut PlayState,
    f: &mut Frame<'_>,
    players: &mut PlayersState,
    specs: &Arc<SpecTable>,
    (at, cell, op): (BlockPos, BlockPos, ContainerOp),
    (seq, now_ms): (u64, u64),
) -> Result<Done, Reject> {
    let spot = [cell.x, cell.y, cell.z];
    let world = f.streamer.world_mut();
    let (chests, furnaces) = (&mut p.base.chests, &mut p.base.furnaces);
    let (mut boxes, shared) = open_boxes(
        (chests, furnaces),
        world,
        &p.base.items.clone(),
        (at, spot),
        true,
    );
    let shared = shared.ok_or(Reject::Missing)?;
    let action = Action::Container { pos: spot, op };
    let kind = action.kind();
    let request = Request {
        player: LOCAL_PLAYER,
        op: p.actions.next_op + 1,
        now_ms,
        seq,
        action,
        expect: Vec::new(),
    };
    let snap = TerrainSnap::aboard(specs.clone(), spot);
    let views = BaseViews {
        player: &*players,
        terrain: &snap,
        containers: &boxes,
        drops: p.base.loose.all(),
        gate: &mw_runtime::action::OpenGate,
    };
    let done = run_base(&views, &request)?;
    let mut writer = WorldWriter {
        world,
        reg: f.registry,
        refused: 0,
    };
    let mut hosts = BaseHosts {
        players,
        terrain_store: &mut writer,
        terrain: &mut p.actions.terrain,
        containers: &mut boxes,
        drops: p.base.loose.drops_mut(),
    };
    commit(done.stages, kind, &mut hosts, now_ms);
    sync_box(&boxes, &shared, cell);
    Ok((done.output, done.handoff))
}
