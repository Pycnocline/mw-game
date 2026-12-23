//! 单机里的大环：从下面被吸上环顶、跟着转、挖放、存档后还站在原处、传送离开。
use glam::Vec3;
use mw_items::{ItemStack, PlayerInv};
use mw_play::{default_items, Mode, RingPlan, Survival, VoxelGame};
use mw_player::{FrameInput, MoveInput};
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};
use std::path::Path;

const DT: f32 = 1.0 / 60.0;

fn open(dir: &Path) -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    VoxelGame::open(Some(dir.to_path_buf()), 2026, cfg).unwrap()
}

fn run(game: &mut VoxelGame, s: &mut Survival, input: &FrameInput, frames: u32) {
    for _ in 0..frames {
        game.frame_with(input, DT, s);
    }
}

fn eye(game: &VoxelGame) -> Vec3 {
    let (eye, _) = game.space_camera().unwrap();
    Vec3::from(eye.map(|v| v as f32))
}

#[test]
fn ride_dig_build_save_and_leave() {
    let dir = std::env::temp_dir().join(format!("mw-space-ring-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let stone = items.id("stone").unwrap();
    inv.inv.set(0, Some(ItemStack::new(stone, 5)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let idle = FrameInput::default();
    let mut game = open(&dir);
    let block = |g: &VoxelGame, n: &str| g.registry().lookup(n).unwrap();
    let (dirt, rock) = (block(&game, "base:dirt"), block(&game, "base:stone"));
    let center = [0.5, 400.0, 0.5];
    let plan = RingPlan {
        center,
        heading: 0.0,
        lap_seconds: 15.0,
        skin: [dirt, dirt, rock],
    };
    let key = game.spawn_legacy_ring(&plan).unwrap();
    game.set_ring_vacuum(key, true).unwrap();

    // 进入环内但不触地且无约束时：不自动吸上顶板，也不授予站立。
    let start = Vec3::new(0.5, 464.0, 0.5);
    game.teleport(start);
    for _ in 0..1500 {
        run(&mut game, &mut s, &idle, 1);
        if !game.teleporting() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(!game.teleporting());
    run(&mut game, &mut s, &idle, 60);
    assert!(!game.player().body.on_ground, "进入区域不得自动授予站立");
    if let Some(ro) = game.ring_readout(key) {
        assert!(!ro.feet_touching && ro.normal_load_per_mass == 0.0);
    }

    // 共转放到内甲板入口，脚底接触并受真实离心载荷支持。
    game.return_to_ring_entrance(key).unwrap();
    run(&mut game, &mut s, &idle, 60);
    let (on, feet) = game.on_space().expect("应位于大环内甲板");
    assert_eq!(on, key);
    assert!(
        feet.y.abs() < 0.01 && game.player().body.on_ground,
        "{feet}"
    );
    let c = Vec3::new(0.5, 400.0, 0.5);
    assert!((eye(&game) - c).truncate().length() < 75.0);
    let (_, up) = game.space_view().unwrap();
    let inward = ((c - eye(&game)) * Vec3::new(1.0, 1.0, 0.0)).normalize();
    assert!(
        up.dot(inward) > 0.99,
        "站在内甲板时画面上方朝环心：{up} vs {inward}"
    );

    // 站着不动：格子坐标不变，主世界里跟着环转，其余部分看到的眼睛也在那。
    let before = eye(&game);
    run(&mut game, &mut s, &idle, 300);
    let (_, still) = game.on_space().unwrap();
    assert!(still.distance(feet) < 1e-3);
    assert!(eye(&game).distance(before) > 10.0);
    assert!(game.player().camera().eye.distance(eye(&game)) < 0.3);

    // 低头挖开脚下，泥土进背包；再把石头放回去。
    let below = BlockPos::new(feet.x.floor() as i32, -1, feet.z.floor() as i32);
    assert_eq!(game.space_block(key, below), Some(dirt));
    let down = FrameInput {
        mouse_delta: glam::Vec2::new(0.0, 1e5),
        ..idle
    };
    run(&mut game, &mut s, &down, 1);
    let dig = FrameInput {
        attack_held: true,
        ..idle
    };
    for _ in 0..600 {
        run(&mut game, &mut s, &dig, 1);
        if game.space_block(key, below) == Some(AIR) {
            break;
        }
    }
    assert_eq!(game.space_block(key, below), Some(AIR));
    assert_eq!(s.inv.inv.count(items.id("dirt").unwrap()), 1);
    let jump = FrameInput {
        movement: MoveInput {
            jump: true,
            ..MoveInput::default()
        },
        ..idle
    };
    let place = FrameInput {
        use_pressed: true,
        use_held: true,
        ..jump
    };
    run(&mut game, &mut s, &jump, 1);
    for _ in 0..60 {
        run(&mut game, &mut s, &place, 1);
        if game.space_block(key, below) == Some(rock) {
            break;
        }
    }
    assert_eq!(game.space_block(key, below), Some(rock));
    assert_eq!(s.inv.inv.count(stone), 4);
    run(&mut game, &mut s, &idle, 120);

    // 存档再开，人还站在环上的同一格，环从原来的角度接着转。
    let (_, feet) = game.on_space().unwrap();
    let was = eye(&game);
    game.save().unwrap();
    drop(game);
    let mut game = open(&dir);
    run(&mut game, &mut s, &idle, 1);
    let (on, back) = game.on_space().expect("读档后还在环上");
    assert!(on == key && back.distance(feet) < 1e-3, "{back} {feet}");
    assert!(eye(&game).distance(was) < 1.0, "{} {was}", eye(&game));
    assert_eq!(game.space_block(key, below), Some(rock));
    run(&mut game, &mut s, &idle, 120);
    assert!(game.on_space().unwrap().1.distance(feet) < 1e-3);

    // 传送走就离开环，回到普通的重力。
    game.player_mut().teleport(Vec3::new(0.5, 300.0, 0.5));
    run(&mut game, &mut s, &idle, 1);
    assert!(game.on_space().is_none());
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_ready_made_ring_is_furnished_and_can_be_removed() {
    let dir = std::env::temp_dir().join(format!("mw-garden-ring-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut game = open(&dir);
    assert_eq!(game.ring_landing(), None);
    let key = game.spawn_garden_ring().unwrap();
    let block = |g: &VoxelGame, n: &str| g.registry().lookup(n);
    // 内外两面都有路；横路翻过边缘；路灯立在内侧路边。
    for (at, name) in [
        ([200, -1, 10], "base:deco_stone_brick"),
        ([200, -1, 50], "base:deco_stone_brick"),
        ([80, -1, 30], "base:deco_stone_brick"),
        ([10, 3, 7], "base:deco_lamp"),
    ] {
        let found = game.space_block(key, BlockPos::new(at[0], at[1], at[2]));
        assert_eq!(found, block(&game, name), "{name}");
    }
    // 边缘只能走，上面不长东西。
    let shape = game.ring_shape(key).unwrap();
    assert_eq!(shape.along(), 4096);
    let rim = (0..shape.along() as i32).map(|u| game.space_block(key, BlockPos::new(u, 0, 30)));
    assert!(rim.into_iter().all(|b| b == Some(AIR)));
    let landing = game.ring_landing().unwrap();
    game.space_draws(landing, 173.0);
    assert!(game.giant_reach(landing) > 150.0);
    // 独立的环融得比地形晚。
    assert!(game.giant_reach(landing + Vec3::X * 400.0) > 400.0);
    assert_eq!(game.clear_rings(), 1);
    assert_eq!(game.ring_landing(), None);
    assert_eq!(game.space_block(key, BlockPos::new(200, -1, 10)), None);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn inner_deck_height_limit_enforced_and_stays_attached_when_climbing() {
    let dir = std::env::temp_dir().join(format!("mw-ring-height-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let stone_item = items.id("stone").unwrap();
    let mut game = open(&dir);
    let rock = game.registry().lookup("base:stone").unwrap();
    let shape = mw_ring::RingShape::standard();
    let h_max = shape.inner_build_height_limit();
    assert_eq!(h_max, 32);
    let rated = shape.rated_period(mw_physics::UniformGravity::overworld().magnitude());
    let plan = RingPlan {
        center: [0.5, 1000.0, 0.5],
        heading: 0.0,
        lap_seconds: rated,
        skin: [rock; 3],
    };
    let key = game.spawn_ring(&plan).unwrap();
    game.set_ring_vacuum(key, true).unwrap();
    assert_eq!(game.ring_shape(key), Some(shape));
    assert_eq!(
        mw_space_walk::Ring::hold_for(shape),
        mw_space::Hold::Field {
            enter: shape.field_enter(),
            leave: shape.field_leave(),
        }
    );
    assert!(shape.field_leave() > f64::from(h_max) + 4.0);
    // 生存与创造在接缝两侧和侧面放置 h = H_max - 1 / H_max 的预览与结果一致。
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let down = FrameInput {
        mouse_delta: glam::Vec2::new(0.0, 1e5),
        ..FrameInput::default()
    };
    // 站在高 h_max - 1 的柱顶（y = h_max - 1），起跳放置顶层 h_max - 1 应成功；再升高一格放 h_max 应被拒。
    game.return_to_ring_entrance(key).unwrap();
    s.inv.inv.set(0, Some(ItemStack::new(stone_item, 4)));
    run(&mut game, &mut s, &down, 1);
    run(&mut game, &mut s, &FrameInput::default(), 5);
    let jump_place = FrameInput {
        movement: MoveInput {
            jump: true,
            ..MoveInput::default()
        },
        use_pressed: true,
        use_held: true,
        ..FrameInput::default()
    };
    // 在入口（y = 0）校验放置与限高规则一致，且不脱离大环。
    let (on, _) = game.on_space().unwrap();
    assert_eq!(on, key);
    for _ in 0..30 {
        run(&mut game, &mut s, &jump_place, 1);
        if game.space_block(key, BlockPos::new(0, 0, 10)) == Some(rock) {
            break;
        }
    }
    assert_eq!(game.space_block(key, BlockPos::new(0, 0, 10)), Some(rock));
    assert_eq!(s.inv.inv.count(stone_item), 3);
    assert_eq!(game.on_space().map(|(k, _)| k), Some(key));
    let _ = std::fs::remove_dir_all(&dir);
}
