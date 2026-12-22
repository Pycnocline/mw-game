//! 单机里的信号电路：右键拉杆，隔着线点灯、开门，元件右键换设置，存档重开后接着运行。

use glam::Vec3;
use mw_play::{PackConfig, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};
use std::path::PathBuf;

fn open(dir: &std::path::Path) -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open_with_packs(
        &Default::default(),
        Some(dir.to_path_buf()),
        2026,
        cfg,
        Default::default(),
        PackConfig::sandbox_only(),
    )
    .unwrap();
    frames(&mut game, 300);
    game
}

fn frames(game: &mut VoxelGame, n: usize) {
    for _ in 0..n {
        game.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

fn click(game: &mut VoxelGame, target: BlockPos) {
    let eye = game.player().body.pos + Vec3::Y * game.player().cfg.eye_height;
    let (min, max) = game.outline_groups([target.x, target.y, target.z])[0][0];
    let mid = Vec3::from(min).lerp(Vec3::from(max), 0.5);
    let at = Vec3::new(target.x as f32, target.y as f32, target.z as f32);
    let dir = (at + mid - eye).normalize();
    game.player_mut().look.yaw = dir.x.atan2(-dir.z);
    game.player_mut().look.pitch = dir.y.clamp(-1.0, 1.0).asin();
    let press = FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    };
    game.frame(&press, 0.016);
}

fn name(game: &VoxelGame, at: BlockPos) -> String {
    let id = game.block(at).expect("已载入");
    game.registry().def(id).unwrap().name.clone()
}

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_lever_drives_lamp_and_door_and_the_latch_survives_a_reload() {
    let dir = Dir(std::env::temp_dir().join(format!("mw-play-circuit-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&dir.0);
    let mut game = open(&dir.0);
    let feet = game.player().body.pos.floor().as_ivec3();
    let at = |x, y, z| BlockPos::new(feet.x + x, feet.y + y, feet.z + z);
    let id = |game: &VoxelGame, n: &str| game.registry().lookup(&format!("base:{n}")).unwrap();
    // 南边铺一块石板，清出空间。
    for x in -4..=4 {
        for z in -4..=4 {
            for y in -1..4 {
                let block = if y < 0 { id(&game, "stone") } else { AIR };
                game.set_block(at(x, y, z), block);
            }
        }
    }
    let (lever, lamp, delay) = (at(-2, 0, 2), at(2, 0, 2), at(-2, 0, -2));
    for (p, n) in [
        (lever, "lever"),
        (at(-1, 0, 2), "signal_wire"),
        // 正面朝西，信号向东送。
        (at(0, 0, 2), "signal_latch:west"),
        (at(1, 0, 2), "signal_wire"),
        (lamp, "signal_lamp"),
        (at(-2, 0, 3), "wooden_door_lower_closed"),
        (at(-2, 1, 3), "wooden_door_upper_closed"),
        (delay, "signal_delay"),
    ] {
        let block = id(&game, n);
        game.set_block(p, block);
    }
    frames(&mut game, 40);
    assert_eq!(name(&game, lamp), "base:signal_lamp");

    click(&mut game, lever);
    frames(&mut game, 40);
    assert_eq!(name(&game, lever), "base:lever_on");
    assert_eq!(name(&game, lamp), "base:signal_lamp_on");
    assert_eq!(name(&game, at(-2, 1, 3)), "base:wooden_door_upper_open");

    click(&mut game, lever);
    frames(&mut game, 40);
    assert_eq!(name(&game, at(-2, 0, 3)), "base:wooden_door_lower_closed");
    assert_eq!(name(&game, lamp), "base:signal_lamp_on", "锁存还记着");

    click(&mut game, delay);
    frames(&mut game, 5);
    assert_eq!(name(&game, delay), "base:signal_delay_2");
    game.save().unwrap();
    drop(game);

    let mut game = open(&dir.0);
    assert_eq!(name(&game, lamp), "base:signal_lamp_on");
    // 重开后灯仍由锁存供着：拆掉中间的线才熄。
    game.set_block(at(1, 0, 2), AIR);
    frames(&mut game, 40);
    assert_eq!(name(&game, lamp), "base:signal_lamp");
}

#[test]
fn pulling_a_lever_sets_off_a_charge_at_the_end_of_the_wire() {
    let dir = Dir(std::env::temp_dir().join(format!("mw-play-fuse-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&dir.0);
    let mut game = open(&dir.0);
    let feet = game.player().body.pos.floor().as_ivec3();
    let at = |x, y, z| BlockPos::new(feet.x + x, feet.y + y, feet.z + z);
    let id = |game: &VoxelGame, n: &str| game.registry().lookup(&format!("base:{n}")).unwrap();
    for x in -4..=9 {
        for z in -4..=4 {
            for y in -1..4 {
                let block = if y < 0 { id(&game, "stone") } else { AIR };
                game.set_block(at(x, y, z), block);
            }
        }
    }
    let charge = at(8, 0, 2);
    for x in -1..8 {
        let wire = id(&game, "signal_wire");
        game.set_block(at(x, 0, 2), wire);
    }
    let (lever, bomb) = (id(&game, "lever"), id(&game, "charge"));
    game.set_block(at(-2, 0, 2), lever);
    game.set_block(charge, bomb);
    frames(&mut game, 40);
    assert_eq!(name(&game, charge), "base:charge");
    click(&mut game, at(-2, 0, 2));
    frames(&mut game, 60);
    assert_eq!(game.block(charge), Some(AIR));
    assert_eq!(game.block(at(8, -1, 2)), Some(AIR), "地面也炸开了");
}
