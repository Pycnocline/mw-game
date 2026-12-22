//! 玩家用单精度的格子坐标，空间换算用双精度，两边在这里对接。
use glam::Vec3;
use mw_motion::{Pose, Quat};
use mw_player::{Carried, Look, Player};
use mw_space::{Grid, Mover, Placed, View};
use std::f64::consts::TAU;

/// 主世界：直格子，不动。
pub(crate) const OUTSIDE: Placed = Placed {
    grid: Grid::Straight,
    pose: Pose::REST,
};

pub(crate) fn d3(v: Vec3) -> [f64; 3] {
    v.as_dvec3().to_array()
}

pub(crate) fn f3(v: [f64; 3]) -> Vec3 {
    Vec3::from(v.map(|v| v as f32))
}

fn raised(p: Vec3, height: f32) -> [f64; 3] {
    d3(p + Vec3::Y * height)
}

/// 玩家的镜头在外层世界里的转动，`tilt` 是还没扶正的部分。
pub(crate) fn camera(player: &Player, at: &Placed, tilt: Quat) -> Quat {
    let look = mw_space::Look {
        yaw: f64::from(player.look.yaw),
        pitch: f64::from(player.look.pitch),
    };
    at.turn_at(d3(player.body.pos))
        .then_inner(look.turn())
        .then_inner(tilt)
}

/// 把玩家从 `from` 换到 `to`。换的是眼睛的位置，所以上下颠倒时画面也不跳。
pub(crate) fn between(player: &Player, from: &Placed, to: &Placed, tilt: Quat) -> (Carried, View) {
    let eye = player.body.eye_height;
    let outer = from.leave(Mover {
        at: raised(player.body.pos, eye),
        velocity: d3(player.body.vel),
    });
    let inner = to.enter(outer);
    let before = to.point_in(from.point_out(raised(player.previous(), eye)));
    let before = to.grid.near(before, inner.at);
    let limit = f64::from(player.cfg.pitch_limit);
    let ground = to.turn_at(inner.at);
    let view = View::reframe(camera(player, from, tilt), ground, limit);
    let carried = Carried {
        pos: f3(inner.at) - Vec3::Y * eye,
        previous: f3(before) - Vec3::Y * eye,
        vel: f3(inner.velocity),
        look: Look {
            yaw: view.look.yaw.rem_euclid(TAU) as f32,
            pitch: view.look.pitch as f32,
        },
    };
    (carried, view)
}
