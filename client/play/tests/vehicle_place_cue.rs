//! 组装成载具上放置方块时的音效提示回归测试。
use glam::Vec3;
use mw_items::{ItemStack, PlayerInv};
use mw_play::{default_items, Mode, SpaceBlockAction, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};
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
    VoxelGame::open(Some(dir.to_path_buf()), 2026, cfg).unwrap()
}

fn load(game: &mut VoxelGame, s: &mut Survival) {
    for _ in 0..500 {
        game.frame_with(&FrameInput::default(), DT, s);
        let ready = [-30, 0, 30].into_iter().all(|x| {
            [-30, 0, 30]
                .into_iter()
                .all(|z| game.block(BlockPos::new(x, FLOOR, z)).is_some())
        });
        if ready {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("区块没有载入");
}

fn build_cart(game: &mut VoxelGame, core: BlockPos) {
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

fn face_point(game: &mut VoxelGame, target: Vec3) {
    let way = (target - game.player().camera().eye).normalize();
    let look = &mut game.player_mut().look;
    (look.yaw, look.pitch) = (way.x.atan2(-way.z), way.y.asin());
}

fn assert_near(got: [f32; 3], expected: Vec3) {
    let dist = (Vec3::from_array(got) - expected).length();
    assert!(
        dist < 0.1,
        "音效坐标偏离过大: got={got:?}, expected={expected:?}, dist={dist}"
    );
}

fn place_input() -> FrameInput {
    FrameInput {
        use_pressed: true,
        use_held: true,
        ..FrameInput::default()
    }
}

#[test]
fn vehicle_place_emits_world_positioned_cues_and_skips_disallowed() {
    let dir = std::env::temp_dir().join(format!("mw-vehicle-place-sfx-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (items, _) = default_items().unwrap();
    let plank_item = items.id("plank").expect("木板");
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv.set(0, Some(ItemStack::new(plank_item, 8)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let mut game = open(&dir);
    let body_item = (0..items.len() as u32)
        .map(mw_items::ItemId)
        .find(|&id| {
            game.bindings()
                .block_of(id)
                .is_some_and(|b| game.registry().body(b).is_some())
        })
        .expect("应存在占多格、不能直接放上行驶中载具的方块");
    s.inv.inv.set(1, Some(ItemStack::new(body_item, 2)));
    let idle = FrameInput::default();
    game.player_mut().body.can_fly = true;
    game.player_mut().body.flying = true;
    game.player_mut()
        .teleport(Vec3::new(0.5, FLOOR as f32 + 1.0, 0.5));
    load(&mut game, &mut s);

    let stone = game.registry().lookup("base:stone").unwrap();
    let planks = game.registry().lookup("base:planks").unwrap();
    for x in -40..40 {
        for z in -40..40 {
            game.set_block(BlockPos::new(x, FLOOR, z), stone);
        }
    }
    let core = BlockPos::new(0, FLOOR + 2, 10);
    build_cart(&mut game, core);
    let key = game.launch_vehicle(core).expect("载具组装成功");
    game.player_mut().body.flying = false;
    game.player_mut().body.can_fly = false;
    for _ in 0..20 {
        game.frame_with(&idle, DT, &mut s);
    }

    // 站在车外在车边木板外侧放一块木板：应产生 Place 提示且坐标对应新格中心。
    let pose = game.vehicle_pose(key).unwrap();
    let world_of = |p: [f64; 3]| Vec3::from(pose.point_out(p).map(|v| v as f32));
    let beside = world_of([5.5, 0.0, 0.5]);
    game.player_mut()
        .teleport(Vec3::new(beside.x, FLOOR as f32 + 1.0, beside.z));
    for _ in 0..20 {
        game.frame_with(&idle, DT, &mut s);
    }
    assert!(game.on_space().is_none(), "应站在车外地面上");
    face_point(&mut game, world_of([2.95, 0.6, 0.5]));
    game.frame_with(&idle, DT, &mut s);
    assert_eq!(game.space_aim().map(|a| a.cell), Some([2, 0, 0]));
    let out = game.frame_with(&place_input(), DT, &mut s);
    let cue = out
        .space_mining
        .expect("站在车外向载具放置木板应产生 Place 提示");
    assert_eq!(cue.action, SpaceBlockAction::Place);
    assert_eq!(cue.block, planks);
    assert_eq!(game.space_block(key, BlockPos::new(3, 0, 0)), Some(planks));
    let pose_now = game.vehicle_pose(key).unwrap();
    assert_near(
        cue.at,
        Vec3::from(pose_now.point_out([3.5, 0.5, 0.5]).map(|v| v as f32)),
    );

    // 站在车上向甲板放一块木板：也应产生 Place 提示且坐标对应新格中心。
    game.player_mut().teleport(world_of([0.5, 1.02, 2.5]));
    for _ in 0..20 {
        game.frame_with(&idle, DT, &mut s);
    }
    assert_eq!(
        game.on_space().map(|(k, _)| k),
        Some(key),
        "应站在载具甲板上"
    );
    let pose = game.vehicle_pose(key).unwrap();
    face_point(
        &mut game,
        Vec3::from(pose.point_out([-0.5, 0.9, 2.5]).map(|v| v as f32)),
    );
    game.frame_with(&idle, DT, &mut s);
    assert_eq!(game.space_aim().map(|a| a.cell), Some([-1, 0, 2]));
    let out = game.frame_with(&place_input(), DT, &mut s);
    let cue = out
        .space_mining
        .expect("站在车上向载具放置木板应产生 Place 提示");
    assert_eq!(cue.action, SpaceBlockAction::Place);
    assert_eq!(cue.block, planks);
    assert_eq!(game.space_block(key, BlockPos::new(-1, 1, 2)), Some(planks));
    let pose_now = game.vehicle_pose(key).unwrap();
    assert_near(
        cue.at,
        Vec3::from(pose_now.point_out([-0.5, 1.5, 2.5]).map(|v| v as f32)),
    );

    // 切到占多格的整机方块：Yard::takes 拒绝上车，不产生 Place 提示且格内仍为空气。
    let pick_body = FrameInput {
        slot_key: Some(1),
        ..idle
    };
    game.frame_with(&pick_body, DT, &mut s);
    face_point(
        &mut game,
        Vec3::from(pose_now.point_out([1.5, 0.9, 2.5]).map(|v| v as f32)),
    );
    game.frame_with(&idle, DT, &mut s);
    let out = game.frame_with(&place_input(), DT, &mut s);
    assert_ne!(
        out.space_mining.map(|c| c.action),
        Some(SpaceBlockAction::Place),
        "拒绝上车的方块不应发出放置音效提示"
    );
    assert_eq!(game.space_block(key, BlockPos::new(1, 1, 2)), Some(AIR));
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}
