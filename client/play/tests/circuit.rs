//! 单机里的信号电路：右键拉杆，隔着线点灯、开门，元件右键换设置，存档重开后接着运行。

use glam::Vec3;
use mw_play::build_tool::BuildCommand;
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
    // 等身边的区块都载入，之前放方块会落空。
    let feet = game.player().body.pos.floor().as_ivec3();
    let near = |game: &VoxelGame| {
        let ends = [-5, 5].map(|d| [-2, 4].map(|y| [[d, y, d], [d, y, -d]]));
        let mut all = ends.into_iter().flatten().flatten();
        all.all(|[x, y, z]| {
            let at = BlockPos::new(feet.x + x, feet.y + y, feet.z + z);
            game.block(at).is_some()
        })
    };
    for _ in 0..100 {
        frames(&mut game, 30);
        if near(&game) {
            break;
        }
    }
    game
}

fn frames(game: &mut VoxelGame, n: usize) {
    for _ in 0..n {
        game.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

fn aim(game: &mut VoxelGame, target: BlockPos) {
    let eye = game.player().body.pos.as_vec3() + Vec3::Y * game.player().cfg.eye_height;
    let (min, max) = game.outline_groups([target.x, target.y, target.z])[0][0];
    let mid = Vec3::from(min).lerp(Vec3::from(max), 0.5);
    let at = Vec3::new(target.x as f32, target.y as f32, target.z as f32);
    let dir = (at + mid - eye).normalize();
    game.player_mut().look.yaw = dir.x.atan2(-dir.z);
    game.player_mut().look.pitch = dir.y.clamp(-1.0, 1.0).asin();
}

fn click(game: &mut VoxelGame, target: BlockPos) {
    aim(game, target);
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

/// 框住 `a` 到 `b`：像玩家那样各对准一次。
fn select(game: &mut VoxelGame, a: BlockPos, b: BlockPos) {
    for corner in [a, b] {
        aim(game, corner);
        game.request_build(BuildCommand::Corner);
        game.frame(&FrameInput::default(), 0.016);
    }
}

#[test]
fn a_boxed_circuit_runs_inside_a_chip_and_its_copy() {
    let dir = Dir(std::env::temp_dir().join(format!("mw-play-chip-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&dir.0);
    let mut game = open(&dir.0);
    let feet = game.player().body.pos.floor().as_ivec3();
    let at = |x, y, z| BlockPos::new(feet.x + x, feet.y + y, feet.z + z);
    let id = |game: &VoxelGame, n: &str| game.registry().lookup(&format!("base:{n}")).unwrap();
    for x in -4..=4 {
        for z in -4..=4 {
            for y in -1..4 {
                let block = if y < 0 { id(&game, "stone") } else { AIR };
                game.set_block(at(x, y, z), block);
            }
        }
    }
    // 南边一条反相电路，正面都朝西，信号向东；东边和北边各一片空白芯片，西侧接拉杆，东侧接灯。
    let (left, right) = (at(-1, 0, 3), at(1, 0, 3));
    let (first, second) = (at(0, 0, -3), at(0, 0, -2));
    for (p, n) in [
        (left, "signal_pin:west"),
        (at(0, 0, 3), "signal_inverter:west"),
        (right, "signal_pin:west"),
        (first, "signal_chip"),
        (at(-1, 0, -3), "lever"),
        (at(1, 0, -3), "signal_lamp"),
        (second, "signal_chip"),
        (at(1, 0, -2), "signal_lamp"),
    ] {
        let block = id(&game, n);
        game.set_block(p, block);
    }
    frames(&mut game, 40);
    click(&mut game, first);
    frames(&mut game, 40);
    assert_eq!(
        name(&game, first),
        "base:signal_chip",
        "没选框时空白芯片不变"
    );

    select(&mut game, left, right);
    click(&mut game, first);
    frames(&mut game, 40);
    assert_eq!(name(&game, first), "base:signal_chip_on");
    assert_eq!(
        name(&game, at(1, 0, -3)),
        "base:signal_lamp_on",
        "没有输入，反相后亮"
    );
    assert_eq!(
        name(&game, at(0, 0, 3)),
        "base:signal_inverter_on:west",
        "原电路还在"
    );
    click(&mut game, at(-1, 0, -3));
    frames(&mut game, 40);
    assert_eq!(name(&game, at(1, 0, -3)), "base:signal_lamp");

    click(&mut game, first);
    click(&mut game, second);
    frames(&mut game, 40);
    assert_eq!(name(&game, second), "base:signal_chip_on");
    assert_eq!(name(&game, at(1, 0, -2)), "base:signal_lamp_on");

    game.save().unwrap();
    drop(game);
    let mut game = open(&dir.0);
    click(&mut game, at(-1, 0, -3));
    frames(&mut game, 40);
    assert_eq!(name(&game, at(1, 0, -3)), "base:signal_lamp_on");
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
    let (lever, bomb) = (id(&game, "lever"), id(&game, "tnt"));
    game.set_block(at(-2, 0, 2), lever);
    game.set_block(charge, bomb);
    frames(&mut game, 40);
    assert_eq!(name(&game, charge), "base:tnt");
    click(&mut game, at(-2, 0, 2));
    frames(&mut game, 60);
    assert_eq!(game.block(charge), Some(AIR));
    assert_eq!(game.block(at(8, -1, 2)), Some(AIR), "地面也炸开了");
}
