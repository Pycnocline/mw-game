//! 单机主循环附着空间掉落步进测试（#2673）：大环、加速环、载具、空间隔离与帧率无关性。

use glam::Vec3;
use mw_items::{ItemId, ItemStack, PlayerInv};
use mw_mod_drops::{DropLocation, DEFAULT_DIM};
use mw_play::{default_items, Mode, RingPlan, RingSpinMode, Survival, VoxelGame};
use mw_player::{FrameInput, MoveInput};
use mw_space_store::SpaceKey;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};
use std::path::Path;

fn cfg(h: i32) -> StreamConfig {
    StreamConfig {
        radius_h: h,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn spawn_ring(game: &mut VoxelGame, center: [f64; 3], lap_seconds: f64) -> SpaceKey {
    let stone = game.registry().lookup("base:stone").unwrap();
    let plan = RingPlan {
        center,
        heading: 0.0,
        lap_seconds,
        skin: [stone; 3],
    };
    let key = game.spawn_ring(&plan).unwrap();
    game.set_ring_vacuum(key, true).unwrap();
    key
}

fn drop_at(game: &mut VoxelGame, loc: &DropLocation, pos: [f32; 3], item: ItemId) {
    game.drop_item_in(loc.clone(), pos, ItemStack::new(item, 1), 64, 30.0);
}

fn run_frames(game: &mut VoxelGame, s: &mut Survival, input: &FrameInput, dt: f32, n: u32) {
    for _ in 0..n {
        game.frame_with(input, dt, s);
    }
}

fn build_car(game: &mut VoxelGame, core: BlockPos) {
    let id = |n: &str| game.registry().lookup(n).unwrap();
    let planks = id("base:planks");
    let wheel = id("base:vehicle_wheel");
    let engine = id("base:vehicle_engine");
    let middle = game.registry().variant(id("base:vehicle_core"), 2).unwrap();
    for x in -2i32..=2 {
        for z in -2i32..=2 {
            let b = match (x.abs(), z.abs()) {
                (0, 0) => middle,
                (1, 0) => engine,
                _ => planks,
            };
            game.set_block(core.offset([x, 0, z]), b);
            if (x.abs(), z.abs()) == (2, 2) {
                game.set_block(core.offset([x, -1, z]), wheel);
            }
        }
    }
}

fn open_with_floor(dir: &Path, floor: i32, s: &mut Survival) -> VoxelGame {
    let mut game = VoxelGame::open(Some(dir.to_path_buf()), 2673, cfg(3)).unwrap();
    game.player_mut().body.can_fly = true;
    game.player_mut().body.flying = true;
    let at = Vec3::new(0.5, floor as f32 + 2.0, 0.5);
    game.player_mut().teleport(at);
    for _ in 0..500 {
        game.frame_with(&FrameInput::default(), 1.0 / 60.0, s);
        let ready = [-20, 0, 20].into_iter().all(|x| {
            [-20, 0, 20]
                .into_iter()
                .all(|z| game.block(BlockPos::new(x, floor, z)).is_some())
        });
        if ready {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let stone = game.registry().lookup("base:stone").unwrap();
    for x in -30..=30 {
        for z in -30..=30 {
            game.set_block(BlockPos::new(x, floor, z), stone);
        }
    }
    game
}

#[test]
fn ring_drop_advances_in_frame_with_while_overworld_stays_separate() {
    let (items, _) = default_items().unwrap();
    let mut game = VoxelGame::open(None, 2673, cfg(2)).unwrap();
    let dirt = items.id("dirt").unwrap();
    let key = spawn_ring(&mut game, [0.5, 400.0, 0.5], 120.0);
    let ring_loc = DropLocation::in_space(DEFAULT_DIM, key.0);
    let ow = DropLocation::overworld();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };

    drop_at(&mut game, &ring_loc, [0.5, 8.0, 0.5], dirt);
    game.drop_item([0.5, 195.66, 0.5], ItemStack::new(dirt, 1), 64, 30.0);
    let ow_before = game.loose_items_in(&ow).next().unwrap().pos;
    assert_eq!(game.loose_items_in(&ring_loc).next().unwrap().pos[1], 8.0);

    run_frames(&mut game, &mut s, &FrameInput::default(), 1.0 / 60.0, 30);
    let ring_after = game.loose_items_in(&ring_loc).next().unwrap();
    let ow_after = game.loose_items_in(&ow).next().unwrap();
    assert!((ring_after.pos[1] - 8.0).abs() > 0.1, "{ring_after:?}");
    assert!(ring_after.age > 0.45 && ring_after.delay < 29.6);
    assert!(ow_after.pos[1] < ow_before[1] - 0.5);
    assert_eq!(game.loose_items_in(&ring_loc).count(), 1);
    assert_eq!(game.loose_items_in(&ow).count(), 1);
}

#[test]
fn ring_spin_and_analytical_euler_accel_drive_space_drops_independently() {
    let (items, _) = default_items().unwrap();
    let mut game = VoxelGame::open(None, 2673, cfg(2)).unwrap();
    let dirt = items.id("dirt").unwrap();
    let rest_key = spawn_ring(&mut game, [0.5, 400.0, 0.5], 0.0);
    let ramp_key = spawn_ring(&mut game, [500.5, 400.0, 500.5], 0.0);
    let mode = RingSpinMode::Forward { lap_seconds: 10.0 };
    game.set_ring_spin(ramp_key, mode, 2000).unwrap();
    let rest_loc = DropLocation::in_space(DEFAULT_DIM, rest_key.0);
    let ramp_loc = DropLocation::in_space(DEFAULT_DIM, ramp_key.0);
    drop_at(&mut game, &rest_loc, [0.5, 8.0, 0.5], dirt);
    drop_at(&mut game, &ramp_loc, [0.5, 8.0, 0.5], dirt);

    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    run_frames(&mut game, &mut s, &FrameInput::default(), 1.0 / 60.0, 60);
    let rest = game.loose_items_in(&rest_loc).next().unwrap();
    let ramp = game.loose_items_in(&ramp_loc).next().unwrap();
    assert_eq!(game.loose_items_in(&DropLocation::overworld()).count(), 0);
    let diff = (ramp.pos[0] - rest.pos[0]).abs() + (ramp.pos[1] - rest.pos[1]).abs();
    assert!(diff > 1e-2, "rest={rest:?}, ramp={ramp:?}");
    assert!((ramp.vel[0] - rest.vel[0]).abs() > 1e-2);
}

#[test]
fn moving_vehicle_space_drop_steps_under_real_frame_sample() {
    let dir = std::env::temp_dir().join(format!("mw-space-drops-vehicle-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let dirt = items.id("dirt").unwrap();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    let floor = 180;
    let mut game = open_with_floor(&dir, floor, &mut s);
    let core = BlockPos::new(0, floor + 2, 10);
    build_car(&mut game, core);
    game.player_mut().body.flying = false;
    game.player_mut().body.can_fly = false;

    let key = game.launch_vehicle(core).expect("启动载具");
    let loc = DropLocation::in_space(DEFAULT_DIM, key.0);
    drop_at(&mut game, &loc, [0.5, 4.0, 0.5], dirt);
    let forward = FrameInput {
        movement: MoveInput {
            forward: 1.0,
            ..MoveInput::default()
        },
        ..FrameInput::default()
    };
    run_frames(&mut game, &mut s, &forward, 1.0 / 60.0, 60);
    let pose = game.vehicle_pose(key).unwrap();
    assert!(pose.velocity[2] < -2.0, "pose={pose:?}");
    let drop_item = game.loose_items_in(&loc).next().unwrap();
    assert!(drop_item.pos[1] < 2.0, "drop={drop_item:?}");
    assert!(drop_item.age > 0.9, "age={}", drop_item.age);
    assert_eq!(game.loose_items_in(&DropLocation::overworld()).count(), 0);
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ring_drop_observation_rates_match_fixed_120hz_steps() {
    let run = |hz: u32| -> (u64, [f32; 3], [f32; 3]) {
        let (items, _) = default_items().unwrap();
        let mut game = VoxelGame::open(None, 2673, cfg(2)).unwrap();
        let dirt = items.id("dirt").unwrap();
        let key = spawn_ring(&mut game, [0.5, 400.0, 0.5], 20.0);
        let loc = DropLocation::in_space(DEFAULT_DIM, key.0);
        drop_at(&mut game, &loc, [0.5, 8.0, 0.5], dirt);
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        let dt = 1.0 / hz as f32;
        run_frames(&mut game, &mut s, &FrameInput::default(), dt, hz / 2);
        let d = game.loose_items_in(&loc).next().unwrap();
        (d.id, d.pos, d.vel)
    };
    let (id30, p30, v30) = run(30);
    let (id60, p60, v60) = run(60);
    let (id144, p144, v144) = run(144);
    assert_eq!(id30, id60);
    assert_eq!(id60, id144);
    for i in 0..3 {
        assert!((p30[i] - p60[i]).abs() < 1e-3 && (p60[i] - p144[i]).abs() < 0.05);
        assert!((v30[i] - v60[i]).abs() < 1e-3 && (v60[i] - v144[i]).abs() < 0.05);
    }
}
