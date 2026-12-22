//! 单机直格舱乘员集成测试（#2484）：真实载具加速、离座单次速度换算、起跳与存档重载。
use glam::Vec3;
use mw_items::PlayerInv;
use mw_play::{default_items, Mode, Survival, VoxelGame};
use mw_player::{FrameInput, MoveInput};
use mw_space::{Grid, Placed};
use mw_space_walk::leave_cabin_mover;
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
    VoxelGame::open(Some(dir.to_path_buf()), 2484, cfg).unwrap()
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

fn build_car(game: &mut VoxelGame, core: BlockPos) {
    let id = |n: &str| game.registry().lookup(n).unwrap();
    let [planks, wheel, engine, middle] = [
        "base:planks",
        "base:vehicle_wheel",
        "base:vehicle_engine",
        "base:vehicle_core",
    ]
    .map(id);
    let middle = game.registry().variant(middle, 2).unwrap();
    for x in -2i32..=2 {
        for z in -2i32..=2 {
            let block = match (x.abs(), z.abs()) {
                (0, 0) => middle,
                (1, 0) => engine,
                _ => planks,
            };
            game.set_block(core.offset([x, 0, z]), block);
            if (x.abs(), z.abs()) == (2, 2) {
                game.set_block(core.offset([x, -1, z]), wheel);
            }
        }
    }
}

#[test]
fn moving_vehicle_unseat_jump_and_reload_preserve_cabin_continuity() {
    let dir = std::env::temp_dir().join(format!("mw-cabin-2484-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    let idle = FrameInput::default();
    let forward = FrameInput {
        movement: MoveInput {
            forward: 1.0,
            ..MoveInput::default()
        },
        ..idle
    };
    let mut game = open(&dir);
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
    let core = BlockPos::new(0, FLOOR + 2, 10);
    build_car(&mut game, core);
    game.player_mut().body.flying = false;
    game.player_mut().body.can_fly = false;

    let key = game.launch_vehicle(core).expect("启动载具");
    run(&mut game, &mut s, &idle, 20);
    run(&mut game, &mut s, &forward, 60);
    let pose_before = game.vehicle_pose(key).unwrap();
    assert!(
        pose_before.velocity[2] < -2.0,
        "载具应向 -Z 加速：{pose_before:?}"
    );

    // 离座瞬间：使用单次 surface_velocity 换算外层速度，不能清零，也不能叠加双倍速度。
    game.leave_vehicle();
    assert_eq!(game.driving(), None);
    let (on, inner) = game.on_space().expect("离座后站在甲板上");
    assert_eq!(on, key);
    let expected = leave_cabin_mover(
        &Placed {
            grid: Grid::Straight,
            pose: pose_before,
        },
        inner.as_dvec3().to_array(),
        [0.0; 3],
    );
    let vel = game.player().body.vel;
    assert!(
        (vel.z - expected.velocity[2] as f32).abs() < 0.25,
        "离座外层速度应单次换算：{vel:?} vs {:?}",
        expected.velocity
    );

    // 在移动甲板上起跳不脱离载具。
    let jump = FrameInput {
        movement: MoveInput {
            jump: true,
            ..MoveInput::default()
        },
        ..idle
    };
    run(&mut game, &mut s, &jump, 10);
    assert_eq!(game.on_space().map(|(k, _)| k), Some(key));

    // 等待停稳，存档并重载，载具位置保持连续。
    run(&mut game, &mut s, &idle, 180);
    let rest = game.vehicle_pose(key).unwrap().at;
    let stood = game.player().body.pos;
    game.save().unwrap();
    drop(game);

    let mut game = open(&dir);
    game.player_mut().body.can_fly = true;
    game.player_mut().body.flying = true;
    game.player_mut().teleport(stood);
    wait_loaded(&mut game, &mut s);
    game.player_mut().body.flying = false;
    game.player_mut().body.can_fly = false;
    run(&mut game, &mut s, &idle, 30);
    let after = game.vehicle_pose(key).unwrap().at;
    for i in 0..3 {
        assert!(
            (after[i] - rest[i]).abs() < 0.2,
            "重载后位置不应跳变：{rest:?} vs {after:?}"
        );
    }
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}
