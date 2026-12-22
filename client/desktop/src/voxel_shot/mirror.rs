//! 倒影对照用的小院，`MW_MIRROR=方块名` 时在景观机位四周搭好：前面一堵这种方块的墙，写 1 用金属块；脚下是大理石，
//! 相机背后有树叶、木板、砖和一盏灯。墙里该映出背后这些画面外的东西。
//! 写 `lamps` 改搭一间封顶的暗屋：地上一排排柱子，顶上二十四盏灯，看柱子有没有影子。

use glam::{IVec3, Vec3};
use mw_play::{VistaView, VoxelGame};
use mw_world::{BlockPos, BlockRegistry};

/// 院子向前、向后、向两边各多少格，净高多少格。
const FRONT: i32 = 7;
const BACK: i32 = 9;
/// 暗屋向前多深。
const DEEP: i32 = 24;
const SIDE: i32 = 8;
const HIGH: i32 = 7;

/// 没设 `MW_MIRROR` 时什么也不做，返回有没有搭。
pub fn build(game: &mut VoxelGame, at: &VistaView) -> Result<bool, String> {
    let Ok(wall) = std::env::var("MW_MIRROR") else {
        return Ok(false);
    };
    let wall = if wall == "1" {
        "base:metal_block"
    } else {
        &wall
    };
    let feet = Vec3::from(at.eye).floor().as_ivec3() - IVec3::Y;
    let out = mw_player::Look {
        yaw: at.yaw.to_radians(),
        pitch: 0.,
    }
    .direction();
    // 院子只朝四个正方向。
    let ahead = if out.x.abs() > out.z.abs() {
        IVec3::X * out.x.signum() as i32
    } else {
        IVec3::Z * out.z.signum() as i32
    };
    let right = IVec3::new(-ahead.z, 0, ahead.x);
    let front = if wall == "lamps" { DEEP } else { FRONT };
    for f in -BACK..=front {
        for s in -SIDE..=SIDE {
            for y in -1..HIGH {
                let name = match wall {
                    "lamps" => hall(f, s, y),
                    _ => plan(f, s, y, wall),
                };
                let id = game.registry().lookup(name);
                let id = id.ok_or_else(|| format!("没有方块 {name}"))?;
                let p = feet + ahead * f + right * s + IVec3::Y * y;
                game.set_block(BlockPos::new(p.x, p.y, p.z), id);
            }
        }
    }
    Ok(true)
}

/// 往前 `f` 格、往右 `s` 格、高 `y` 格处放什么，`wall` 是墙的方块。
fn plan(f: i32, s: i32, y: i32, wall: &str) -> &str {
    match (f, s, y) {
        (_, _, -1) => "base:marble",
        (FRONT, -5..=5, 0..=4) => wall,
        (-6, -6..=-4, 0..=3) => "base:leaves",
        (-6, -2..=0, 0..=2) => "base:planks",
        (-6, 2..=3, 0..=4) => "base:brick",
        (-5, 5, 0) => "base:vault_lamp_lit",
        _ => "base:air",
    }
}

/// 暗屋里的一格：四面墙和顶，每隔四格一根柱子，灯嵌在柱子之间的顶下。
fn hall(f: i32, s: i32, y: i32) -> &'static str {
    if y == -1 {
        return "base:marble";
    }
    if f == -BACK || f == DEEP || s.abs() == SIDE || y == HIGH - 1 {
        return "base:brick";
    }
    match (f.rem_euclid(5), s.rem_euclid(5), y) {
        (0, 0, 0..=3) => "base:planks",
        (2, 2, 5) => "base:vault_lamp_lit",
        _ => "base:air",
    }
}
