//! 单机直格舱实时惯性集成测试（#2674）：
//! 真实 `VoxelGame` 载具在冰面甲板制动时的相对滑行与舱壁阻挡、高空自由落体失重无假地面。
use glam::Vec3;
use mw_items::PlayerInv;
use mw_play::{default_items, Mode, Survival, VoxelGame};
use mw_player::{FrameInput, MoveInput};
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};
use std::path::Path;

const DT: f32 = 1.0 / 60.0;
const FLOOR: i32 = 180;

fn open(dir: &Path) -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 3,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    VoxelGame::open(Some(dir.to_path_buf()), 2674, cfg).unwrap()
}

fn run(game: &mut VoxelGame, s: &mut Survival, input: &FrameInput, frames: u32) {
    for _ in 0..frames {
        let _ = game.frame_with(input, DT, s);
    }
}

fn wait_loaded(game: &mut VoxelGame, s: &mut Survival) {
    for _ in 0..500 {
        run(game, s, &FrameInput::default(), 1);
        let ready = [-20, 0, 20].into_iter().all(|x| {
            [-20, 0, 20]
                .into_iter()
                .all(|z| game.block(BlockPos::new(x, FLOOR, z)).is_some())
        });
        if ready {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("测试区块未载入");
}

fn setup_flat_yard(dir: &Path) -> (VoxelGame, PlayerInv, mw_items::ItemRegistry) {
    let _ = std::fs::remove_dir_all(dir);
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    let mut game = open(dir);
    game.player_mut().body.can_fly = true;
    game.player_mut().body.flying = true;
    game.player_mut()
        .teleport(Vec3::new(0.5, FLOOR as f32 + 2.0, 0.5));
    wait_loaded(&mut game, &mut s);
    let stone = game.registry().lookup("base:stone").unwrap();
    for x in -30..=30 {
        for z in -30..=30 {
            game.set_block(BlockPos::new(x, FLOOR, z), stone);
        }
    }
    game.player_mut().body.flying = false;
    game.player_mut().body.can_fly = false;
    (game, inv, items)
}

#[test]
fn standing_on_braking_ice_deck_slides_and_wall_blocks_clipping() {
    let dir = std::env::temp_dir().join(format!("mw-cabin-ice-2674-{}", std::process::id()));
    let (mut game, mut inv, items) = setup_flat_yard(&dir);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    let id = |n: &str| game.registry().lookup(n).unwrap();
    let [planks, ice, stone, wheel, engine, core_id] = [
        "base:planks",
        "base:ice",
        "base:stone",
        "base:vehicle_wheel",
        "base:vehicle_engine",
        "base:vehicle_core",
    ]
    .map(id);
    let core_block = game.registry().variant(core_id, 2).unwrap();
    let core = BlockPos::new(0, FLOOR + 2, 10);
    // 发动机放在两侧外沿，保证核心旁的 (1, 0, 0) 为冰面且前方 (-Z) 为连续冰跑道直至前舱壁。
    for x in -2i32..=2 {
        for z in -7i32..=2 {
            let block = match (x, z) {
                (0, 0) => core_block,
                (2, 0) | (-2, 0) => engine,
                _ if (-6..=0).contains(&z) && x.abs() <= 1 => ice,
                _ => planks,
            };
            game.set_block(core.offset([x, 0, z]), block);
            if matches!((x.abs(), z), (2, 2) | (2, -7)) {
                game.set_block(core.offset([x, -1, z]), wheel);
            }
        }
    }
    for x in -1..=1 {
        game.set_block(core.offset([x, 1, -7]), stone);
    }

    let idle = FrameInput::default();
    let forward = FrameInput {
        movement: MoveInput {
            forward: 1.0,
            ..MoveInput::default()
        },
        ..idle
    };
    let key = game.launch_vehicle(core).expect("启动冰面载具");
    run(&mut game, &mut s, &idle, 20);
    run(&mut game, &mut s, &forward, 90);
    assert!(
        game.vehicle_pose(key).unwrap().velocity[2] < -2.0,
        "载具应向 -Z 加速"
    );
    game.leave_vehicle();
    let mut saw_decel = false;
    let mut min_vz = 0.0_f32;
    let mut min_z = f32::INFINITY;
    for _ in 0..90 {
        run(&mut game, &mut s, &idle, 1);
        if let Some(smp) = game.vehicle_frame_sample(key) {
            if smp.origin_accel_local[2] > 1.0 {
                saw_decel = true;
            }
        }
        if let Some((on, motion)) = game.on_space_motion() {
            assert_eq!(on, key);
            min_vz = min_vz.min(motion.vel.z);
            min_z = min_z.min(motion.pos.z as f32);
            assert!(
                motion.pos.z >= -6.0 + 0.29,
                "站立滑行不得穿透前舱壁：z={}",
                motion.pos.z
            );
        }
    }
    assert!(saw_decel, "制动期间应采样到正 +Z 参考系加速度");
    assert!(
        min_vz < -0.05 || min_z < 0.4,
        "冰面制动时未固定乘员应保留惯性滑行：min_vz={min_vz}, min_z={min_z}"
    );
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn standing_on_falling_vehicle_deck_has_no_fake_ground() {
    let dir = std::env::temp_dir().join(format!("mw-cabin-fall-2674-{}", std::process::id()));
    let (mut game, mut inv, items) = setup_flat_yard(&dir);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    let id = |n: &str| game.registry().lookup(n).unwrap();
    let [planks, wheel, engine, core_id] = [
        "base:planks",
        "base:vehicle_wheel",
        "base:vehicle_engine",
        "base:vehicle_core",
    ]
    .map(id);
    let core_block = game.registry().variant(core_id, 2).unwrap();
    let core = BlockPos::new(0, FLOOR + 25, 10);
    for x in -2i32..=2 {
        for z in -2i32..=2 {
            let block = match (x.abs(), z.abs()) {
                (0, 0) => core_block,
                (1, 0) => engine,
                _ => planks,
            };
            game.set_block(core.offset([x, 0, z]), block);
            if (x.abs(), z.abs()) == (2, 2) {
                game.set_block(core.offset([x, -1, z]), wheel);
            }
        }
    }
    let key = game.launch_vehicle(core).expect("高空启动载具");
    game.leave_vehicle();
    let idle = FrameInput::default();
    let mut checked_near_zero_load = 0;
    for _ in 0..20 {
        run(&mut game, &mut s, &idle, 1);
        if let Some(smp) = game.vehicle_frame_sample(key) {
            let eff_y = smp.gravity_local[1] - smp.origin_accel_local[1];
            if smp.origin_accel_local[1] < -10.0 && eff_y > -0.5 {
                checked_near_zero_load += 1;
                if let Some(contact) = &game.player().body.contact {
                    assert!(
                        contact.normal_load < 0.5
                            && (f64::from(contact.normal_load) - (-eff_y).max(0.0)).abs() < 0.05,
                        "自由落体舱内法向载荷应等于真实残余重力（受空气阻力微弱影响）：load={}, eff_y={eff_y}",
                        contact.normal_load
                    );
                }
            }
        }
    }
    assert!(
        checked_near_zero_load > 5,
        "高空自由下落载具应连续采样到接近失重的有效加速度：{checked_near_zero_load}"
    );
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}
