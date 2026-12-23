//! 低矮方块、高栅栏与梯子对玩家移动的影响。

use glam::Vec3;
use mw_player::body::Body;
use mw_player::CellVec;
use mw_player::{Aabb, Medium, MoveInput, PlayerConfig, VoxelView};

/// 地面在 y<0；`x == 2` 处竖着一排给定高度的薄墙或台阶，`ladder` 为 `x == -1` 的梯子。
struct Room {
    height: f32,
    ladder: bool,
}

impl VoxelView for Room {
    fn medium(&self, c: CellVec) -> Medium {
        if c.y < 0 || (c.y == 0 && c.x == 2) || (self.ladder && c.x == -2) {
            Medium::Solid
        } else {
            Medium::Air
        }
    }

    fn collision_boxes(&self, c: CellVec) -> Option<Vec<Aabb>> {
        (c.y == 0 && c.x == 2).then(|| {
            vec![Aabb {
                min: Vec3::ZERO.as_dvec3(),
                max: Vec3::new(1.0, self.height, 1.0).as_dvec3(),
            }]
        })
    }

    fn climbable(&self, c: CellVec) -> bool {
        self.ladder && c.x == -1 && c.y >= 0
    }
}

fn walk(room: &Room, start: Vec3, input: MoveInput, yaw: f32, steps: u32) -> Body {
    let cfg = PlayerConfig::default();
    let mut body = Body::new(start, &cfg);
    for _ in 0..steps {
        body.step(room, &cfg, yaw, &input, 1.0 / cfg.tick_hz);
    }
    body
}

/// 朝 +x 走。
const EAST: f32 = std::f32::consts::FRAC_PI_2;

fn forward(jump: bool) -> MoveInput {
    MoveInput {
        forward: 1.0,
        jump,
        ..MoveInput::default()
    }
}

#[test]
fn half_height_block_is_walked_up() {
    let room = Room {
        height: 0.5,
        ladder: false,
    };
    let body = walk(&room, Vec3::new(1.0, 0.0, 0.5), forward(false), EAST, 30);
    assert!((body.pos.y - 0.5).abs() < 0.01, "{:?}", body.pos);
}

#[test]
fn a_fence_cannot_be_jumped() {
    let room = Room {
        height: 1.5,
        ladder: false,
    };
    let body = walk(&room, Vec3::new(1.0, 0.0, 0.5), forward(true), EAST, 120);
    assert!(body.pos.x < 2.0, "{:?}", body.pos);
}

#[test]
fn a_ladder_goes_up_when_pushing_into_the_wall_and_slows_the_way_down() {
    let room = Room {
        height: 1.0,
        ladder: true,
    };
    // 朝 -x 顶着墙走。
    let up = walk(&room, Vec3::new(-0.5, 0.0, 0.5), forward(false), -EAST, 120);
    assert!(up.pos.y > 2.0, "{:?}", up.pos);
    let down = walk(
        &room,
        Vec3::new(-0.5, 10.0, 0.5),
        MoveInput::default(),
        0.0,
        30,
    );
    let cfg = PlayerConfig::default();
    let slid = (10.0 - down.pos.y) as f32;
    assert!(
        slid > 0.0 && slid <= cfg.climb_speed * 30.0 / cfg.tick_hz + 0.01,
        "{slid}"
    );
}
