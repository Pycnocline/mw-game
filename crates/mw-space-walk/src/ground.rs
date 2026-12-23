//! 脚下是哪个空间的地面。
use crate::convert::{d3, p3};
use crate::rider::{Nearby, Rider};
use mw_player::{Medium, Player, VoxelView};
use mw_space::Grid;
use mw_space_store::SpaceKey;
use mw_world::BlockRegistry;

/// 往脚下找空间地面时最多找多深，格。
const PROBE: i32 = 6;

/// 环面的上方与竖直方向夹角的余弦至少这么大，才能从环上踩到主世界的地面。约 45 度。
const SAME_UP: f64 = 0.7;

/// 脚离这个空间的地面多远。
pub(crate) fn distance<R: BlockRegistry>(
    rider: &Rider,
    player: &Player,
    n: &Nearby<'_>,
    reg: &R,
) -> f64 {
    let p = if Some(n.key) == rider.current {
        player.body.pos.to_array()
    } else {
        n.placed.point_in(rider.outer_feet(player))
    };
    if let Grid::Ring(_) = n.placed.grid {
        return p[1].max(0.0);
    }
    let view = n.view(reg);
    let foot = p3(p);
    let cell = foot.floor().as_ivec3();
    (0..=PROBE)
        .map(|d| cell - glam::IVec3::Y * d)
        .find(|c| view.medium(*c) == Medium::Solid)
        .map_or(f64::INFINITY, |c| {
            let top = f64::from(c.y) + f64::from(view.solid_height(c));
            (foot.y - top).max(0.0)
        })
}

/// 从上一帧到现在，脚是否从上方碰到了别的空间的方块。返回那个空间和落脚处的格子坐标。
pub(crate) fn landing<R: BlockRegistry>(
    rider: &Rider,
    player: &Player,
    nearby: &[Nearby<'_>],
    registry: &R,
) -> Option<(SpaceKey, [f64; 3])> {
    if player.body.on_ground || player.body.flying {
        return None;
    }
    let now = rider.outer_feet(player);
    let last = rider.last.unwrap_or(now);
    let others = nearby.iter().filter(|n| Some(n.key) != rider.current);
    for n in others {
        let to = n.placed.point_in(now);
        let from = n.placed.grid.near(n.placed.point_in(last), to);
        let falling = n.placed.enter(rider.here.leave(mw_space::Mover {
            at: player.body.pos.to_array(),
            velocity: d3(player.body.vel),
        }));
        if falling.velocity[1] > 0.0 {
            continue;
        }
        if let Some(feet) = floor_between(&n.view(registry), from, to) {
            return Some((n.key, feet));
        }
    }
    None
}

/// 脚沿直线从 `from` 到 `to`，途中第一处踩得住的地面。
fn floor_between(view: &dyn VoxelView, from: [f64; 3], to: [f64; 3]) -> Option<[f64; 3]> {
    let steps = 1 + ((from[1] - to[1]).abs() * 4.0).min(64.0) as i32;
    (0..=steps).find_map(|i| {
        let t = f64::from(i) / f64::from(steps);
        let p = [0, 1, 2].map(|a| from[a] + (to[a] - from[a]) * t);
        let foot = p3(p);
        let c = foot.floor().as_ivec3();
        let top = f64::from(c.y) + f64::from(view.solid_height(c));
        let above = view.medium(c + glam::IVec3::Y) != Medium::Solid;
        let held = view.medium(c) == Medium::Solid && above && top - foot.y < 0.6;
        held.then_some([p[0], top, p[2]])
    })
}

/// 在大环上离地时，脚是否从上方落到了主世界的方块上，例如登环桥。返回主世界的落脚处。
///
/// 两边的上方差得太多时不算：环侧面的人蹭到柱子，不该被拽正。
pub(crate) fn outside_landing(
    rider: &Rider,
    player: &Player,
    outside: &dyn VoxelView,
) -> Option<[f64; 3]> {
    let ring = rider.current.is_some() && matches!(rider.here.grid, Grid::Ring(_));
    if !ring || player.body.on_ground || player.body.flying {
        return None;
    }
    let at = player.body.pos.to_array();
    let up = rider.here.turn_at(at).apply([0.0, 1.0, 0.0]);
    let velocity = d3(player.body.vel);
    let falling = rider.here.leave(mw_space::Mover { at, velocity }).velocity[1] <= 0.0;
    if up[1] < SAME_UP || !falling {
        return None;
    }
    let now = rider.outer_feet(player);
    floor_between(outside, rider.last.unwrap_or(now), now)
}
