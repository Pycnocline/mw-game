//! 实用方块：弹跳垫免伤并弹起，升降台跳跃上行。
#[allow(dead_code)]
mod common;
use common::cfg;
use glam::Vec3;
use mw_play::VoxelGame;
use mw_player::{FrameInput, MoveInput};
use mw_world::{BlockPos, BlockRegistry};
use std::time::{Duration, Instant};

fn settle(g: &mut VoxelGame) {
    let deadline = Instant::now() + Duration::from_secs(60);
    let loaded = |g: &VoxelGame| {
        let p = g.player().body.pos;
        g.block(BlockPos::new(
            p.x.floor() as i32,
            p.y.floor() as i32 - 1,
            p.z.floor() as i32,
        ))
        .is_some()
    };
    while Instant::now() < deadline && !(g.player().body.on_ground && !g.teleporting() && loaded(g))
    {
        g.frame(&FrameInput::default(), 1. / 60.);
        std::thread::sleep(Duration::from_millis(5));
    }
    // 平台可能跨到邻近区块，多等一会儿让周围也流入。
    for _ in 0..100 {
        g.frame(&FrameInput::default(), 1. / 60.);
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn put(g: &mut VoxelGame, name: &str, at: BlockPos) {
    let id = g.registry().lookup(name).expect("方块表里有它");
    g.set_block(at, id);
    assert_eq!(g.block(at), Some(id), "区块已加载才能放");
}

/// 在玩家头顶高处放一块 `name`，把玩家放到它上方 `drop` 格，落到停稳。返回落下期间受到的伤害。
fn fall_onto(name: &str, drop: f32) -> (VoxelGame, u32) {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    settle(&mut g);
    let at = g.player().body.pos;
    let (x, z) = (at.x.floor() as i32, at.z.floor() as i32);
    let y = at.y.floor() as i32 + 10;
    // 脚下垫一块大平台，免得掉到别处。
    for dx in -1..=1 {
        for dz in -1..=1 {
            put(&mut g, name, BlockPos::new(x + dx, y, z + dz));
        }
    }
    // 清出平台上方的空间：出生点附近可能有树冠。
    for dx in -1..=1 {
        for dz in -1..=1 {
            for dy in 1..=12 {
                g.set_block(BlockPos::new(x + dx, y + dy, z + dz), mw_world::AIR);
            }
        }
    }
    let hp = g.vitals_view().health;
    g.teleport(Vec3::new(
        x as f32 + 0.5,
        y as f32 + 1.0 + drop,
        z as f32 + 0.5,
    ));
    for _ in 0..120 {
        g.frame(&FrameInput::default(), 0.016);
    }
    let lost = hp - g.vitals_view().health;
    (g, lost)
}

#[test]
fn a_bounce_pad_takes_the_fall_damage_and_throws_the_player_up() {
    let (_, plain) = fall_onto("base:stone", 8.0);
    assert!(plain > 0, "对照：同样的落差落在石头上要受伤");
    let (g, lost) = fall_onto("base:bounce_pad", 8.0);
    assert_eq!(lost, 0, "弹跳垫免坠落伤害");
    assert!(g.player().body.pos.y > 0.0);
}

#[test]
fn a_lift_pad_jumps_to_the_next_pad_in_the_column() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    settle(&mut g);
    let at = g.player().body.pos;
    let (x, z) = (at.x.floor() as i32, at.z.floor() as i32);
    // 玩家站的那一格（地面之上）放下面一块，七格之上放另一块。
    let y = at.y.floor() as i32;
    put(&mut g, "base:lift_pad", BlockPos::new(x, y, z));
    put(&mut g, "base:lift_pad", BlockPos::new(x, y + 7, z));
    g.teleport(Vec3::new(x as f32 + 0.5, y as f32 + 0.3, z as f32 + 0.5));
    for _ in 0..30 {
        g.frame(&FrameInput::default(), 0.016);
    }
    assert!(g.player().body.on_ground, "先站稳在下面那块上");
    let jump = FrameInput {
        movement: MoveInput {
            jump: true,
            ..MoveInput::default()
        },
        ..FrameInput::default()
    };
    g.frame(&jump, 0.016);
    let top = g.player().body.pos.y as f32;
    assert!(
        (top - (y as f32 + 7.0 + 0.25)).abs() < 0.3,
        "到了上面那块：{top}"
    );
}
