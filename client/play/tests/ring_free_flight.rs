//! #2668 单机无接触飞掠大环与内甲板抛物空间/速度验收测试。
use glam::Vec3;
use mw_items::{ItemStack, PlayerInv};
use mw_mod_drops::{DropLocation, DEFAULT_DIM};
use mw_play::{default_items, Mode, RingSpinMode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;

const DT: f32 = 1.0 / 60.0;

fn open() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    VoxelGame::open(None, 2668, cfg).unwrap()
}

fn fly_past(
    mode: Option<RingSpinMode>,
    offset_from_center: Vec3,
    vel: Vec3,
) -> (Vec3, Vec3, f32, f32) {
    let mut game = open();
    let ring_key = mode.map(|m| game.spawn_habitat_test_ring(m).unwrap().0);
    let center = if let Some(key) = ring_key {
        let shape = game.ring_shape(key).unwrap();
        let feet = game.player().body.pos;
        Vec3::new(
            feet.x as f32,
            feet.y as f32 + (shape.radius() + shape.rim() + 38.0) as f32,
            feet.z as f32 - 130.0,
        )
    } else {
        let shape = mw_ring::RingShape::standard();
        let feet = game.player().body.pos;
        Vec3::new(
            feet.x as f32,
            feet.y as f32 + (shape.radius() + shape.rim() + 38.0) as f32,
            feet.z as f32 - 130.0,
        )
    };
    game.player_mut().body.can_fly = true;
    game.player_mut().body.flying = true;
    game.player_mut().look.yaw = 0.4;
    game.player_mut().look.pitch = -0.15;
    game.player_mut().teleport(center + offset_from_center);
    game.player_mut().body.vel = vel;
    for _ in 0..60 {
        game.frame(&FrameInput::default(), DT);
        assert!(
            game.on_space().is_none(),
            "飞行经过大环不得被吸入局部坐标系：{mode:?}"
        );
        if let Some(key) = ring_key {
            let ro = game.ring_readout(key).unwrap();
            assert!(!ro.in_volume && !ro.feet_touching && ro.normal_load_per_mass == 0.0);
        }
    }
    let b = &game.player().body;
    (
        b.pos.as_vec3(),
        b.vel,
        game.player().look.yaw,
        game.player().look.pitch,
    )
}

#[test]
fn flying_outside_and_through_ring_matches_no_ring_baseline() {
    let shape = mw_ring::RingShape::standard();
    let r_out = (shape.radius() + shape.rim()) as f32;
    let r_in = shape.inner_deck_radius() as f32;
    // 外壁 8 格悬停、沿轴心穿越、偏心穿越（离内甲板 8 格）。
    for (offset, vel) in [
        (Vec3::new(r_out + 8.0, 0.0, 0.0), Vec3::ZERO),
        (Vec3::new(0.0, 0.0, -30.0), Vec3::new(0.0, 0.0, 10.0)),
        (Vec3::new(r_in - 8.0, 0.0, -30.0), Vec3::new(0.0, 0.0, 10.0)),
    ] {
        let base = fly_past(None, offset, vel);
        for mode in [
            RingSpinMode::Rest,
            RingSpinMode::Forward { lap_seconds: 30.0 },
            RingSpinMode::Reverse { lap_seconds: 30.0 },
        ] {
            let got = fly_past(Some(mode), offset, vel);
            assert!(
                (got.0 - base.0).length() < 1e-4,
                "offset={offset}, mode={mode:?}: {got:?} vs {base:?}"
            );
            assert!(
                (got.1 - base.1).length() < 1e-4,
                "vel mismatch: {got:?} vs {base:?}"
            );
            assert!(
                (got.2 - base.2).abs() < 1e-5,
                "yaw forced: {got:?} vs {base:?}"
            );
            assert!(
                (got.3 - base.3).abs() < 1e-5,
                "pitch forced: {got:?} vs {base:?}"
            );
        }
    }
}

#[test]
fn throw_on_rotating_inner_deck_uses_ring_space_and_preserves_player_relative_vel() {
    let (items, _) = default_items().unwrap();
    let dirt = items.id("dirt").unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv.set(0, Some(ItemStack::new(dirt, 4)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let mut game = open();
    let (key, _) = game
        .spawn_habitat_test_ring(RingSpinMode::Forward { lap_seconds: 30.0 })
        .unwrap();
    game.return_to_ring_entrance(key).unwrap();
    game.frame_with(&FrameInput::default(), DT, &mut s);
    let (_, before_motion) = game.on_space_motion().unwrap();
    assert!(game.throw_held(&mut s, false));
    let ring_loc = DropLocation::in_space(DEFAULT_DIM, key.0);
    assert_eq!(game.loose_items_in(&DropLocation::overworld()).count(), 0);
    let drop_item = game
        .loose_items_in(&ring_loc)
        .next()
        .expect("应生成在大环空间内");
    assert!(
        (drop_item.pos[1] - (before_motion.pos.y as f32 + game.player().body.eye_height - 0.2))
            .abs()
            < 0.3
    );
    assert_eq!(drop_item.count, 1);
    assert_eq!(s.inv.inv.count(dirt), 3);
}
