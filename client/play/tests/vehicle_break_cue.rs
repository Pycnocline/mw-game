//! 组装成载具后破坏方块时的挖掘与破坏音效提示回归测试。
use glam::Vec3;
use mw_items::{ItemStack, PlayerInv};
use mw_play::{default_items, Mode, SpaceBlockAction, SpaceBlockCue, Survival, VoxelGame};
use mw_player::FrameInput;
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

#[test]
fn vehicle_dig_and_break_emit_world_positioned_cues() {
    let dir = std::env::temp_dir().join(format!("mw-vehicle-sfx-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let mut game = open(&dir);
    let idle = FrameInput::default();
    let dig = FrameInput {
        attack_held: true,
        ..idle
    };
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
    for _ in 0..30 {
        game.frame_with(&idle, DT, &mut s);
    }

    // 站在车外挖掘边缘木板：应先后产生 Dig 与 Break 提示，坐标落在主世界该方块中心。
    let pose = game.vehicle_pose(key).unwrap();
    let world_of = |p: [f64; 3]| Vec3::from(pose.point_out(p).map(|v| v as f32));
    let beside = world_of([5.0, 0.0, 0.5]);
    game.player_mut()
        .teleport(Vec3::new(beside.x, FLOOR as f32 + 1.0, beside.z));
    for _ in 0..20 {
        game.frame_with(&idle, DT, &mut s);
    }
    assert!(game.on_space().is_none(), "应站在车外地面上");
    let edge_center = world_of([2.95, 0.6, 0.5]);
    face_point(&mut game, edge_center);
    game.frame_with(&idle, DT, &mut s);
    assert_eq!(game.space_aim().map(|a| a.cell), Some([2, 0, 0]));

    let mut saw_dig = false;
    let mut break_cue: Option<SpaceBlockCue> = None;
    for _ in 0..300 {
        let out = game.frame_with(&dig, DT, &mut s);
        if let Some(cue) = out.space_mining {
            match cue.action {
                SpaceBlockAction::Dig => {
                    assert_eq!(cue.block, planks);
                    saw_dig = true;
                }
                SpaceBlockAction::Break => {
                    break_cue = Some(cue);
                    break;
                }
                SpaceBlockAction::Place => panic!("挖掘过程中不应产生 Place 提示"),
            }
        }
    }
    assert!(saw_dig, "站在车外挖掘载具木板应产生 Dig 提示");
    let cue = break_cue.expect("站在车外破坏载具木板应产生 Break 提示");
    assert_eq!(cue.block, planks);
    let pose_now = game.vehicle_pose(key).unwrap();
    let edge_now = Vec3::from(pose_now.point_out([2.5, 0.5, 0.5]).map(|v| v as f32));
    assert_near(cue.at, edge_now);

    // 站在车上以创造瞬破拆另一块木板（无前置 Progress 帧）：也应发出 Break 提示。
    s.mode = Mode::Creative;
    let deck = world_of([0.5, 1.02, 2.5]);
    game.player_mut().teleport(deck);
    for _ in 0..20 {
        game.frame_with(&idle, DT, &mut s);
    }
    assert_eq!(
        game.on_space().map(|(k, _)| k),
        Some(key),
        "应站在载具甲板上"
    );
    let pose = game.vehicle_pose(key).unwrap();
    let deck_target = Vec3::from(pose.point_out([-0.5, 0.9, 2.5]).map(|v| v as f32));
    face_point(&mut game, deck_target);
    game.frame_with(&idle, DT, &mut s);
    let aimed = game.space_aim().expect("应瞄准载具甲板方块").cell;
    assert_eq!(aimed, [-1, 0, 2]);
    let instant = FrameInput {
        attack_held: true,
        creative_break: true,
        ..idle
    };
    let out = game.frame_with(&instant, DT, &mut s);
    let cue = out
        .space_mining
        .expect("站在车上瞬破载具木板应产生 Break 提示");
    assert_eq!(cue.action, SpaceBlockAction::Break);
    assert_eq!(cue.block, planks);
    let pose_now = game.vehicle_pose(key).unwrap();
    let deck_now = Vec3::from(
        pose_now
            .point_out([
                aimed[0] as f64 + 0.5,
                aimed[1] as f64 + 0.5,
                aimed[2] as f64 + 0.5,
            ])
            .map(|v| v as f32),
    );
    assert_near(cue.at, deck_now);

    // 再次对着空处点击（目标已变空气），不应误播 Break 提示。
    let out = game.frame_with(&instant, DT, &mut s);
    assert_ne!(
        out.space_mining.map(|c| c.action),
        Some(SpaceBlockAction::Break),
        "空气格不应发出破坏音效提示"
    );
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn vehicle_blocked_break_does_not_emit_break_cue() {
    let dir = std::env::temp_dir().join(format!("mw-vehicle-sfx-full-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let stone_item = items.id("stone").unwrap();
    for slot in 0..inv.inv.len() {
        inv.inv.set(slot, Some(ItemStack::new(stone_item, 64)));
    }
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let mut game = open(&dir);
    let idle = FrameInput::default();
    game.player_mut().body.can_fly = true;
    game.player_mut().body.flying = true;
    game.player_mut()
        .teleport(Vec3::new(0.5, FLOOR as f32 + 1.0, 0.5));
    load(&mut game, &mut s);

    let stone = game.registry().lookup("base:stone").unwrap();
    let chest = game.registry().lookup("base:chest").unwrap();
    for x in -40..40 {
        for z in -40..40 {
            game.set_block(BlockPos::new(x, FLOOR, z), stone);
        }
    }
    let core = BlockPos::new(0, FLOOR + 2, 10);
    build_cart(&mut game, core);
    let chest_pos = core.offset([0, 1, -2]);
    game.set_block(chest_pos, chest);
    // 给箱子放一件东西，背包已满时 `can_unpack` 返回 false，阻止拆下。
    let c = game.chest_at(chest_pos).expect("箱子应已创建");
    c.write()
        .unwrap()
        .set_slot(0, Some(ItemStack::new(stone_item, 1)));
    let key = game.launch_vehicle(core).expect("载具组装成功");
    game.player_mut().body.flying = false;
    game.player_mut().body.can_fly = false;
    for _ in 0..20 {
        game.frame_with(&idle, DT, &mut s);
    }

    let pose = game.vehicle_pose(key).unwrap();
    let world_of = |p: [f64; 3]| Vec3::from(pose.point_out(p).map(|v| v as f32));
    let beside = world_of([0.5, 0.0, -4.5]);
    game.player_mut()
        .teleport(Vec3::new(beside.x, FLOOR as f32 + 1.0, beside.z));
    for _ in 0..20 {
        game.frame_with(&idle, DT, &mut s);
    }
    face_point(&mut game, world_of([0.5, 1.5, -2.5]));
    let instant = FrameInput {
        attack_held: true,
        creative_break: true,
        ..idle
    };
    let out = game.frame_with(&instant, DT, &mut s);
    assert_ne!(
        out.space_mining.map(|c| c.action),
        Some(SpaceBlockAction::Break),
        "背包已满无法拆包时不应发出破坏音效提示"
    );
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}
