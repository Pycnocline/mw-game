//! #2483 旋转居住舱单机试验场景集成测试：静止、正转、反转、急/平滑变速、停转惯性与速度可逆。
use mw_play::{RingSpinMode, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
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

#[test]
fn habitat_test_scene_supports_modes_ramp_return_and_ground_round_trip() {
    let dir = std::env::temp_dir().join(format!("mw-habitat-lab-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut game = open(&dir);
    let idle = FrameInput::default();
    let (key, _entrance) = game
        .spawn_habitat_test_ring(RingSpinMode::Forward { lap_seconds: 30.0 })
        .unwrap();
    game.return_to_ring_entrance(key).unwrap();
    for _ in 0..30 {
        game.frame(&idle, DT);
    }
    let r_in = game.ring_shape(key).unwrap().inner_deck_radius();
    let expected = |lap: f64| (std::f64::consts::TAU / lap).powi(2) * r_in;
    let load30 = expected(30.0);
    let load15 = expected(15.0);
    let r30 = game.ring_readout(key).unwrap();
    assert!(r30.in_volume && r30.feet_touching && !r30.constrained);
    assert!(
        (r30.normal_load_per_mass - load30).abs() / load30 < 0.03,
        "r30={r30:?}, load30={load30}"
    );
    assert_eq!(r30.surface_material, "base:stone");

    // 急加速（0.5 s 内 30s -> 15s，欧拉切向需求远超摩擦上限）会导致真实打滑、载荷低于共转值。
    game.set_ring_spin(key, RingSpinMode::Forward { lap_seconds: 15.0 }, 500)
        .unwrap();
    for _ in 0..60 {
        game.frame(&idle, DT);
    }
    let r_slip = game.ring_readout(key).unwrap();
    assert!(
        r_slip.normal_load_per_mass < load15 * 0.95,
        "急加速应打滑而非瞬移跟上：{r_slip:?}, load15={load15}"
    );

    // 回到入口共转并平滑变速（15 s 内 30s -> 15s），载荷应从 load30 平滑升至 load15。
    game.set_ring_spin(key, RingSpinMode::Forward { lap_seconds: 30.0 }, 100)
        .unwrap();
    for _ in 0..30 {
        game.frame(&idle, DT);
    }
    game.return_to_ring_entrance(key).unwrap();
    for _ in 0..10 {
        game.frame(&idle, DT);
    }
    game.set_ring_spin(key, RingSpinMode::Forward { lap_seconds: 15.0 }, 15_000)
        .unwrap();
    for _ in 0..960 {
        game.frame(&idle, DT);
    }
    let r15 = game.ring_readout(key).unwrap();
    assert!(
        (r15.normal_load_per_mass - load15).abs() / load15 < 0.02,
        "r15={r15:?}, load15={load15}"
    );
    assert_eq!(r15.surface_material, "base:stone");

    // 停转时急刹会保留滑行惯性；送回入口共转后，静止试件在停转环上载荷为零；反转同样支持。
    game.set_ring_spin(key, RingSpinMode::Rest, 100).unwrap();
    for _ in 0..30 {
        game.frame(&idle, DT);
    }
    let r_coast = game.ring_readout(key).unwrap();
    assert!(
        r_coast.normal_load_per_mass > 0.1,
        "急刹停转后滑行者应保留惯性：{r_coast:?}"
    );
    game.return_to_ring_entrance(key).unwrap();
    for _ in 0..10 {
        game.frame(&idle, DT);
    }
    let r0 = game.ring_readout(key).unwrap();
    assert!(
        r0.normal_load_per_mass < 1e-3,
        "静止试件在停转环上载荷应为零：{r0:?}"
    );
    game.set_ring_spin(key, RingSpinMode::Reverse { lap_seconds: 30.0 }, 100)
        .unwrap();
    for _ in 0..30 {
        game.frame(&idle, DT);
    }
    // 零转速且无预压时不凭空带人起转；共转进入反转环后应获得正向法向载荷。
    game.return_to_ring_entrance(key).unwrap();
    for _ in 0..30 {
        game.frame(&idle, DT);
    }
    let r_rev = game.ring_readout(key).unwrap();
    assert!(r_rev.spin_rad_s < -0.15 && r_rev.normal_load_per_mass > load30 * 0.9);

    // 离开到普通地面再回到站内：切换同一时刻世界速度可逆。
    let plan_ring = mw_space_walk::Ring {
        seat: mw_motion::Seat {
            at: [0.5, 400.0, 0.5],
            turn: mw_motion::Quat::IDENTITY,
        },
        drive: mw_motion::Drive::steady(0, 0.0, 1.0 / 30.0),
    };
    let placed = plan_ring.placed(mw_motion::Time::from_ms(0)).unwrap();
    let outer = mw_space::Mover {
        at: [10.0, 329.6, 0.0],
        velocity: [4.0, 1.0, -2.0],
    };
    let back = placed.leave(placed.enter(outer));
    for i in 0..3 {
        assert!((back.velocity[i] - outer.velocity[i]).abs() < 1e-6);
    }
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}
