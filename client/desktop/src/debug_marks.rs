//! F3 调试层和第三人称身体：用细长方块画区块边界、碰撞盒和玩家身体，混进画面的标记里。

use glam::Vec3;
use mw_scene::scene::Cube;

const LINE: f32 = 0.05;
/// 区块边界柱的高度，以玩家为中心上下各一半。
const PILLAR: f32 = 48.;
const CURRENT: u32 = 0xffd23c;
const NEIGHBOUR: u32 = 0x3c8cff;
const HITBOX: u32 = 0xff4040;

fn bar(center: Vec3, size: [f32; 3], color: u32) -> Cube {
    Cube {
        center: center.to_array(),
        size,
        color,
        glow: 1.,
    }
}

/// F3+G：玩家周围区块的竖直边界。当前区块四角画黄色，其余画蓝色。
pub fn chunk_borders(pos: Vec3) -> Vec<Cube> {
    let (cx, cz) = ((pos.x / 16.).floor() as i32, (pos.z / 16.).floor() as i32);
    let mut cubes = Vec::new();
    for gx in (cx - 1)..=(cx + 2) {
        for gz in (cz - 1)..=(cz + 2) {
            let mine = (cx..=cx + 1).contains(&gx) && (cz..=cz + 1).contains(&gz);
            let center = Vec3::new(gx as f32 * 16., pos.y, gz as f32 * 16.);
            let color = if mine { CURRENT } else { NEIGHBOUR };
            cubes.push(bar(center, [LINE, PILLAR, LINE], color));
        }
    }
    cubes
}

/// 以脚下为原点、半宽 `radius`、高 `height` 的盒子框线。
fn frame(feet: Vec3, radius: f32, height: f32, color: u32) -> Vec<Cube> {
    let mid = feet + Vec3::Y * (height / 2.);
    let mut cubes = Vec::new();
    for (sx, sz) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
        let c = mid + Vec3::new(sx * radius, 0., sz * radius);
        cubes.push(bar(c, [LINE, height, LINE], color));
    }
    for y in [0., height] {
        for s in [-1., 1.] {
            let x = feet + Vec3::new(0., y, s * radius);
            cubes.push(bar(x, [radius * 2., LINE, LINE], color));
            let z = feet + Vec3::new(s * radius, y, 0.);
            cubes.push(bar(z, [LINE, LINE, radius * 2.], color));
        }
    }
    cubes
}

/// F3+B：玩家碰撞盒（红）和视线高度的一圈。
pub fn hitbox(feet: Vec3, radius: f32, height: f32, eye: f32) -> Vec<Cube> {
    let mut cubes = frame(feet, radius, height, HITBOX);
    cubes.push(bar(
        feet + Vec3::Y * eye,
        [radius * 2., LINE, LINE],
        0x40ff40,
    ));
    cubes
}

/// 第三人称时的玩家身体：腿、躯干和头，各自一个方块。
pub fn body(feet: Vec3, radius: f32, height: f32) -> Vec<Cube> {
    let part = |y0: f32, y1: f32, w: f32, color: u32| Cube {
        center: (feet + Vec3::Y * ((y0 + y1) / 2. * height)).to_array(),
        size: [w * radius * 2., (y1 - y0) * height, w * radius * 2.],
        color,
        glow: 0.,
    };
    vec![
        part(0., 0.45, 0.9, 0x3a4a8c),
        part(0.45, 0.82, 1., 0x2fa7a0),
        part(0.82, 1., 0.9, 0xe0b48c),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunk_pillars_sit_on_chunk_corners() {
        let cubes = chunk_borders(Vec3::new(20., 70., -3.));
        assert_eq!(cubes.len(), 16);
        assert!(cubes
            .iter()
            .all(|c| c.center[0] % 16. == 0. && c.center[2] % 16. == 0.));
        // 玩家在区块 (1,-1)，当前区块的四个角是 x∈{16,32}, z∈{-16,0}。
        let yellow: Vec<_> = cubes.iter().filter(|c| c.color == CURRENT).collect();
        assert_eq!(yellow.len(), 4);
        for c in yellow {
            assert!([16., 32.].contains(&c.center[0]) && [-16., 0.].contains(&c.center[2]));
        }
    }

    #[test]
    fn hitbox_spans_the_body() {
        let cubes = hitbox(Vec3::new(0., 10., 0.), 0.3, 1.8, 1.62);
        let top = cubes
            .iter()
            .map(|c| c.center[1] + c.size[1] / 2.)
            .fold(f32::MIN, f32::max);
        let low = cubes
            .iter()
            .map(|c| c.center[1] - c.size[1] / 2.)
            .fold(f32::MAX, f32::min);
        assert!((top - 11.8).abs() < 0.1 && (low - 10.).abs() < 0.1);
    }

    #[test]
    fn body_parts_stack_to_full_height() {
        let parts = body(Vec3::ZERO, 0.3, 1.8);
        let sum: f32 = parts.iter().map(|c| c.size[1]).sum();
        assert!((sum - 1.8).abs() < 1e-4);
    }
}
