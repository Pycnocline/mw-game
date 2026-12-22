//! 脚下是哪个空间的地面。
use crate::convert::{d3, f3};
use crate::rider::{Nearby, Rider};
use mw_player::{Medium, Player, VoxelView};
use mw_space::Grid;
use mw_space_store::SpaceKey;
use mw_world::BlockRegistry;

/// 往脚下找空间地面时最多找多深，格。
const PROBE: i32 = 6;

/// 脚离这个空间的地面多远。
pub(crate) fn distance<R: BlockRegistry>(
    rider: &Rider,
    player: &Player,
    n: &Nearby<'_>,
    reg: &R,
) -> f64 {
    let p = if Some(n.key) == rider.current {
        d3(player.body.pos)
    } else {
        n.placed.point_in(rider.outer_feet(player))
    };
    if let Grid::Ring(_) = n.placed.grid {
        return p[1];
    }
    let view = n.view(reg);
    let foot = f3(p);
    let cell = foot.floor().as_ivec3();
    (0..=PROBE)
        .map(|d| cell - glam::IVec3::Y * d)
        .find(|c| view.medium(*c) == Medium::Solid)
        .map_or(f64::INFINITY, |c| {
            let top = c.y as f32 + view.solid_height(c);
            f64::from((foot.y - top).max(0.0))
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
            at: d3(player.body.pos),
            velocity: d3(player.body.vel),
        }));
        if falling.velocity[1] > 0.0 {
            continue;
        }
        let view = n.view(registry);
        let steps = 1 + ((from[1] - to[1]).abs() * 4.0).min(64.0) as i32;
        for i in 0..=steps {
            let t = f64::from(i) / f64::from(steps);
            let p = [0, 1, 2].map(|a| from[a] + (to[a] - from[a]) * t);
            let foot = f3(p);
            let c = foot.floor().as_ivec3();
            let top = c.y as f32 + view.solid_height(c);
            let above = view.medium(c + glam::IVec3::Y) != Medium::Solid;
            if view.medium(c) == Medium::Solid && above && top - foot.y < 0.6 {
                return Some((n.key, [p[0], f64::from(top), p[2]]));
            }
        }
    }
    None
}
