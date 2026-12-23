//! 直格舱体素碰撞、潜行防坠、冰/石材质差异与非法输入防护测试（#2674）。
use glam::Vec3;
use mw_physics::FrameSample;
use mw_player::{MoveInput, Player, PlayerConfig};
use mw_space::Grid;
use mw_space_store::Spaces;
use mw_space_walk::{step_cabin_player, SpaceView};
use mw_world::{BlockDef, BlockPos, BlockRegistry, Registry};

const DT: f32 = 1.0 / 60.0;
const HALF_SEC_FRAMES: usize = 30;

fn registry() -> Registry {
    let mut reg = Registry::new();
    for (i, name) in ["base:stone", "base:ice"].into_iter().enumerate() {
        reg.register(BlockDef::solid(name, i as u32 + 1)).unwrap();
    }
    reg
}

fn flat_space(
    reg: &Registry,
    block_name: &str,
    half_x: i32,
    half_z: i32,
) -> (Spaces, mw_space_store::SpaceKey) {
    let id = reg.lookup(block_name).unwrap();
    let mut spaces = Spaces::new();
    let key = spaces.create(None);
    let space = spaces.get_mut(key).unwrap();
    for x in -half_x..=half_x {
        for z in -half_z..=half_z {
            space.set(BlockPos::new(x, -1, z), id);
        }
    }
    (spaces, key)
}

fn player_at(pos: Vec3) -> Player {
    let mut p = Player::new(pos, PlayerConfig::default());
    p.body.on_ground = true;
    p
}

fn sample_linear(g_y: f64, a0: [f64; 3]) -> FrameSample {
    FrameSample {
        time_ms: 0,
        origin: [0.0; 3],
        gravity_local: [0.0, g_y, 0.0],
        origin_accel_local: a0,
        spin_local: [0.0; 3],
        spin_accel_local: [0.0; 3],
    }
}

#[test]
fn voxel_wall_crouch_edge_ice_material_jump_and_invalid_inputs() {
    let reg = registry();
    let (mut spaces, key) = flat_space(&reg, "base:stone", 2, 2);
    let stone = reg.lookup("base:stone").unwrap();
    for y in 0..=2 {
        spaces
            .get_mut(key)
            .unwrap()
            .set(BlockPos::new(-1, y, 0), stone);
    }
    let view = SpaceView::new(spaces.get(key).unwrap(), &reg, Grid::Straight, Vec3::NEG_Y);

    let hard = sample_linear(-10.0, [14.0, 0.0, 0.0]);
    let mut walled = player_at(Vec3::new(0.5, 0.0, 0.5));
    let mut acc = 0.0;
    for _ in 0..60 {
        step_cabin_player(
            &mut walled,
            &view,
            &hard,
            &MoveInput::default(),
            &mut acc,
            DT,
        );
    }
    assert!(walled.body.pos.x >= 0.3 - 1e-4, "{:?}", walled.body.pos);
    assert!(walled.body.vel.x.abs() < 1e-6);

    let (open_deck, open_key) = flat_space(&reg, "base:stone", 1, 1);
    let open_view = SpaceView::new(
        open_deck.get(open_key).unwrap(),
        &reg,
        Grid::Straight,
        Vec3::NEG_Y,
    );
    let still = FrameSample::stationary(0, [0.0, -10.0, 0.0]);
    let mut sneaker = player_at(Vec3::new(1.5, 0.0, 0.5));
    sneaker.look.yaw = std::f32::consts::FRAC_PI_2;
    let sneak_walk = MoveInput {
        forward: 1.0,
        sneak: true,
        ..MoveInput::default()
    };
    let mut acc_sn = 0.0;
    for _ in 0..60 {
        step_cabin_player(
            &mut sneaker,
            &open_view,
            &still,
            &sneak_walk,
            &mut acc_sn,
            DT,
        );
    }
    assert!(sneaker.body.on_ground && sneaker.body.pos.y.abs() < 1e-4);

    let mut walker = player_at(Vec3::new(1.5, 0.0, 0.5));
    walker.look.yaw = std::f32::consts::FRAC_PI_2;
    let walk = MoveInput {
        forward: 1.0,
        ..MoveInput::default()
    };
    let mut acc_w = 0.0;
    for _ in 0..60 {
        step_cabin_player(&mut walker, &open_view, &still, &walk, &mut acc_w, DT);
    }
    assert!(!walker.body.on_ground && walker.body.pos.y < -0.5);

    let (ice_deck, ice_key) = flat_space(&reg, "base:ice", 8, 8);
    let (stone_deck, stone_key) = flat_space(&reg, "base:stone", 8, 8);
    let ice_view = SpaceView::new(
        ice_deck.get(ice_key).unwrap(),
        &reg,
        Grid::Straight,
        Vec3::NEG_Y,
    );
    let stone_view = SpaceView::new(
        stone_deck.get(stone_key).unwrap(),
        &reg,
        Grid::Straight,
        Vec3::NEG_Y,
    );
    let s4 = sample_linear(-10.0, [4.0, 0.0, 0.0]);
    let mut p_ice = player_at(Vec3::new(0.5, 0.0, 0.5));
    let mut p_stone = player_at(Vec3::new(0.5, 0.0, 0.5));
    let (mut ai, mut ast) = (0.0, 0.0);
    for _ in 0..HALF_SEC_FRAMES {
        step_cabin_player(
            &mut p_ice,
            &ice_view,
            &s4,
            &MoveInput::default(),
            &mut ai,
            DT,
        );
        step_cabin_player(
            &mut p_stone,
            &stone_view,
            &s4,
            &MoveInput::default(),
            &mut ast,
            DT,
        );
    }
    assert!((p_stone.body.pos.x - 0.5).abs() < 1e-4);
    assert!(p_ice.body.pos.x < 0.25, "{:?}", p_ice.body.pos);

    let before = p_stone.body.pos;
    let bad = sample_linear(f64::NAN, [0.0; 3]);
    step_cabin_player(
        &mut p_stone,
        &stone_view,
        &bad,
        &MoveInput::default(),
        &mut ast,
        DT,
    );
    step_cabin_player(
        &mut p_stone,
        &stone_view,
        &s4,
        &MoveInput::default(),
        &mut ast,
        0.0,
    );
    assert_eq!(p_stone.body.pos, before);
}
