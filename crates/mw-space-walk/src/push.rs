//! 别的空间的方块扫过来时，把人推开。
use crate::convert::{d3, f3, p3};
use glam::{DVec3, IVec3, Vec3};
use mw_player::{collide::sweep, Medium, Player, VoxelView};
use mw_space::Placed;

/// 身体上取三个球，离脚底的高度占身高的比例（下球高出半径在 45° 斜面上的投影，避免先擦脚面阻断落地）。
const BALLS: [f32; 3] = [0.25, 0.53, 0.82];

/// 推完以后还嵌着这么深就算被夹住，格。
const CRUSHED: f32 = 0.12;

/// 玩家所在的空间。
pub(crate) struct Home<'a> {
    pub view: &'a dyn VoxelView,
    pub placed: Placed,
}

/// 把人推出 `other` 的方块，返回是否被夹住。位移受所在空间的方块阻挡，不会被推进墙里。
pub(crate) fn push(player: &mut Player, home: &Home<'_>, other: &Home<'_>) -> bool {
    if deepest(player, home, other).is_none() {
        return false;
    }
    // 贴着两面墙时一次推不干净，多来几遍。
    for _ in 0..4 {
        let Some((out, ball)) = deepest(player, home, other) else {
            return false;
        };
        shift(player, home, out);
        follow(player, home, other, out, ball);
    }
    deepest(player, home, other).is_some_and(|(out, _)| out.length() > CRUSHED)
}

/// 三个球里嵌得最深的：推出方向（外层世界）和球心（外层世界）。
fn deepest(player: &Player, home: &Home<'_>, other: &Home<'_>) -> Option<(Vec3, [f64; 3])> {
    let (cfg, body) = (&player.cfg, &player.body);
    let height = if body.crouching {
        cfg.crouch_height
    } else {
        cfg.height
    };
    BALLS
        .iter()
        .filter_map(|k| {
            let ball = home
                .placed
                .point_out((body.pos + DVec3::Y * f64::from(height * *k)).to_array());
            let inside = other.placed.point_in(ball);
            let out = overlap(other.view, p3(inside), cfg.radius)?;
            // 球按格子坐标量，拉伸只影响环面边缘的推力大小，几遍以后照样推净。
            let out = other.placed.turn_at(inside).apply(d3(out));
            Some((f3(out), ball))
        })
        .max_by(|a, b| a.0.length_squared().total_cmp(&b.0.length_squared()))
}

/// 球与实心格的重叠，返回把球推出最深那一格的位移。
fn overlap(v: &dyn VoxelView, ball: DVec3, radius: f32) -> Option<Vec3> {
    let lo = (ball - f64::from(radius)).floor().as_ivec3();
    let hi = (ball + f64::from(radius)).floor().as_ivec3();
    let mut best: Option<Vec3> = None;
    for x in lo.x..=hi.x {
        for y in lo.y..=hi.y {
            for z in lo.z..=hi.z {
                let c = IVec3::new(x, y, z);
                if v.medium(c) != Medium::Solid {
                    continue;
                }
                // 以这一格为原点算，远处也不丢精度。
                let rel = (ball - c.as_dvec3()).as_vec3();
                let max = Vec3::new(1.0, v.solid_height(c), 1.0);
                let out = eject(rel, radius, Vec3::ZERO, max);
                if out.length_squared() > best.map_or(1e-10, |b| b.length_squared()) {
                    best = Some(out);
                }
            }
        }
    }
    best
}

fn eject(ball: Vec3, radius: f32, min: Vec3, max: Vec3) -> Vec3 {
    let gap = ball - ball.clamp(min, max);
    let far = gap.length();
    if far > 1e-5 {
        return gap / far * (radius - far).max(0.0);
    }
    // 球心已在方块里，从最近的面出去。
    let (low, high) = (ball - min, max - ball);
    let mut out = Vec3::ZERO;
    let mut least = f32::INFINITY;
    for a in 0..3 {
        for (depth, sign) in [(low[a], -1.0), (high[a], 1.0)] {
            if depth < least {
                least = depth;
                out = Vec3::ZERO;
                out[a] = sign * (depth + radius);
            }
        }
    }
    out
}

/// 在自己的空间里挪动，逐轴扫掠，碰到自己这边的方块就停。
fn shift(player: &mut Player, home: &Home<'_>, out: Vec3) {
    let turn = home.placed.turn_at(player.body.pos.to_array()).inverse();
    let real = turn.apply(d3(out));
    let step = f3(home.placed.grid.pace(player.body.pos.to_array(), real));
    for axis in [1, 0, 2] {
        let b = player.body.aabb(&player.cfg);
        player.body.pos[axis] += sweep(home.view, &b, axis, f64::from(step[axis]));
    }
}

/// 被推的方向上，速度至少要跟上推过来的表面。
fn follow(player: &mut Player, home: &Home<'_>, other: &Home<'_>, out: Vec3, ball: [f64; 3]) {
    let Some(way) = out.try_normalize() else {
        return;
    };
    let mine = f3(home.placed.pose.surface_velocity(ball));
    let theirs = f3(other.placed.pose.surface_velocity(ball));
    let turn = home.placed.turn_at(player.body.pos.to_array()).inverse();
    let way_here = f3(turn.apply(d3(way)));
    let short = (theirs - mine).dot(way) - player.body.vel.dot(way_here);
    if short > 0.0 {
        player.body.vel += way_here * short;
    }
}
