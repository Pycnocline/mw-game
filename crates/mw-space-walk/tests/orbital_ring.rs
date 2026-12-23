//! #2645 轨道大环自动定速、地表重力统一、内甲板限高与空间进出阈值验收测试。
use glam::Vec3;
use mw_motion::{Quat, Seat, Time};
use mw_physics::{
    ContactState, MaterialDef, MaterialId, UniformGravity, DEFAULT_BASE_GRAVITY, FIXED_DT,
};
use mw_player::testing::GridView;
use mw_player::{Body, MoveInput, PlayerConfig};
use mw_ring::{
    Cell, PlaceCheck, RingShape, Zone, DEFAULT_MIN_GRAVITY_RATIO, DEFAULT_NARROW_EPSILON,
};
use mw_space::Mover;
use mw_space_store::{Spaces, Wrap};
use mw_space_walk::{ring_shape_of, step_ring_point, Ring, SpaceView, SurfaceContactInput};
use mw_world::{BlockDef, BlockId, BlockPos, Registry};
use std::f64::consts::TAU;

fn stone_mat() -> (MaterialId, MaterialId, MaterialDef) {
    (
        MaterialId("base:player".into()),
        MaterialId("base:stone".into()),
        MaterialDef {
            static_friction: 0.98,
            kinetic_friction: 0.98,
            restitution: 0.0,
        },
    )
}

fn input_for(zone: Zone) -> SurfaceContactInput {
    let mat = stone_mat();
    SurfaceContactInput {
        mass: 1.0,
        feet_touching: true,
        gap: 0.0,
        zone,
        material_a: mat.0,
        material_b: mat.1,
        effective: mat.2,
        constraint: None,
        wish_vel_local: None,
    }
}

#[test]
fn player_free_fall_matches_overworld_gravity_and_rated_ring_load() {
    let g_overworld = UniformGravity::overworld().magnitude();
    assert_eq!(g_overworld, DEFAULT_BASE_GRAVITY);
    let cfg = PlayerConfig::default();
    assert!((f64::from(cfg.gravity) - g_overworld).abs() < 1e-6);

    // 自由落体未达终端速度时的 |Δv/Δt| 与普通世界统一地表重力一致。
    let world = GridView::flat();
    let mut body = Body::new(Vec3::new(0.5, 100.0, 0.5), &cfg);
    let v0 = body.vel.y;
    let steps = 60;
    for _ in 0..steps {
        body.step(&world, &cfg, 0.0, &MoveInput::default(), FIXED_DT as f32);
    }
    let dt_total = steps as f64 * FIXED_DT;
    let measured_g = f64::from(body.vel.y - v0).abs() / dt_total;
    assert!(
        (measured_g - g_overworld).abs() / g_overworld < 0.005,
        "measured_g={measured_g}, g_overworld={g_overworld}"
    );

    // 标准轨道大环按实际内甲板半径自动定速，在底部、侧面、顶部与接缝处载荷均在 2% 内匹配 g_surface。
    let shape = RingShape::standard();
    let r0 = shape.inner_deck_radius();
    let period = shape.rated_period(g_overworld);
    let omega = shape.rated_omega(g_overworld);
    assert!((period - TAU * (r0 / g_overworld).sqrt()).abs() < 1e-9);
    assert!((omega - (g_overworld / r0).sqrt()).abs() < 1e-9);
    let ring = Ring {
        seat: Seat {
            at: [0.0, 1000.0, 0.0],
            turn: Quat::IDENTITY,
        },
        drive: Ring::rated_drive(shape, 0, g_overworld, false),
    };
    let n = shape.along() as f64;
    let input = input_for(Zone::Inner);
    for (label, frac) in [
        ("bottom", 0.0),
        ("side", 0.25),
        ("top", 0.5),
        ("seam", (n - 0.1) / n),
    ] {
        let t_ms = (frac * period * 1000.0).round() as i64;
        let (placed, sample) = ring
            .frame_sample_for(shape, Time::from_ms(t_ms), [0.0; 3])
            .unwrap();
        let mut mover = Mover {
            at: [frac * n, 0.0, 10.5],
            velocity: [0.0; 3],
        };
        let (c, _) = step_ring_point(&placed, &sample, &mut mover, &input, FIXED_DT);
        assert!(c.is_supported() && c.state == ContactState::Static);
        let rel = (c.normal_load_per_mass - g_overworld).abs() / g_overworld;
        assert!(
            rel < 0.02,
            "{label}: load={}, g={g_overworld}, rel={rel}",
            c.normal_load_per_mass
        );
    }

    // 最高层 (H_max = 32) 与中层载荷及沿环净距对照。
    let h_max = shape.inner_build_height_limit();
    assert_eq!(h_max, 32);
    for h in [0, h_max / 2, h_max] {
        let s = shape.stretch(f64::from(h), 10.5);
        let expected_ratio = 1.0 - f64::from(h) / r0;
        let deck_along = shape.stretch(0.0, 10.5).along;
        assert!((s.along / deck_along - expected_ratio).abs() < 1e-12);
        let a_h = omega * omega * (r0 - f64::from(h));
        assert!(a_h >= g_overworld * DEFAULT_MIN_GRAVITY_RATIO);
        assert!(s.along / deck_along >= 1.0 - DEFAULT_NARROW_EPSILON);
    }
    let next_ratio =
        shape.stretch(f64::from(h_max + 1), 10.5).along / shape.stretch(0.0, 10.5).along;
    assert!(next_ratio < 1.0 - DEFAULT_NARROW_EPSILON);
}

#[test]
fn period_scaling_reverse_weightlessness_and_height_rules() {
    // 两种内甲板半径（4 倍内半径 -> 周期翻倍）与两种地表重力（4 倍重力 -> 周期减半）。
    let rim = 6.0;
    let r_small = 100.0;
    let r_large = 400.0;
    let along_for = |r0: f64| ((r0 + rim) * TAU / 16.0).round() as u32 * 16;
    let s1 = RingShape::new(along_for(r_small), 80, rim).unwrap();
    let s2 = RingShape::new(along_for(r_large), 80, rim).unwrap();
    let ratio_r = s2.inner_deck_radius() / s1.inner_deck_radius();
    let ratio_t = s2.rated_period(20.0) / s1.rated_period(20.0);
    assert!((ratio_t - ratio_r.sqrt()).abs() < 1e-9);
    assert!((ratio_r - 4.0).abs() < 0.05 && (ratio_t - 2.0).abs() < 0.02);
    assert!((s1.rated_period(80.0) / s1.rated_period(20.0) - 0.5).abs() < 1e-9);

    // 反转时静站重量不变；停转且无外力时失重。
    let shape = RingShape::standard();
    let g = 20.0;
    let input = input_for(Zone::Inner);
    let rev = Ring {
        seat: Seat {
            at: [0.0; 3],
            turn: Quat::IDENTITY,
        },
        drive: Ring::rated_drive(shape, 0, g, true),
    };
    let (placed_r, sample_r) = rev
        .frame_sample_for(shape, Time::from_ms(0), [0.0; 3])
        .unwrap();
    let mut m_rev = Mover {
        at: [10.0, 0.0, 10.5],
        velocity: [0.0; 3],
    };
    let (c_rev, _) = step_ring_point(&placed_r, &sample_r, &mut m_rev, &input, FIXED_DT);
    assert!(sample_r.spin_local[2] < 0.0);
    assert!((c_rev.normal_load_per_mass - g).abs() / g < 0.02);

    let rest = Ring {
        seat: Seat {
            at: [0.0; 3],
            turn: Quat::IDENTITY,
        },
        drive: Ring::rated_drive(shape, 0, 0.0, false),
    };
    let (placed_0, sample_0) = rest
        .frame_sample_for(shape, Time::from_ms(0), [0.0; 3])
        .unwrap();
    let mut m0 = Mover {
        at: [10.0, 0.0, 10.5],
        velocity: [0.0; 3],
    };
    let (c0, _) = step_ring_point(&placed_0, &sample_0, &mut m0, &input, FIXED_DT);
    assert_eq!(c0.normal_load_per_mass, 0.0);
    assert!(!c0.is_supported());

    // 限高规则：跨接缝、从侧面搭出、垫高地基都不可重置；外甲板/圆弧/骨架保持原规则；旧超高块可拆。
    let h_max = shape.inner_build_height_limit();
    for u in [-1, 0, 100, shape.along() as i32 - 1, shape.along() as i32] {
        for s in [0, 10, 20] {
            let ok = Cell { u, h: h_max - 1, s };
            let high = Cell { u, h: h_max, s };
            assert_eq!(shape.check_place(ok), PlaceCheck::Allowed, "{ok:?}");
            assert_eq!(
                shape.check_place(high),
                PlaceCheck::OverHeight { max_height: h_max },
                "{high:?}"
            );
            assert!(shape.buildable(high), "既有超高方块仍可拆除：{high:?}");
        }
    }
    assert_eq!(
        shape.check_place(Cell {
            u: 5,
            h: h_max + 10,
            s: 50
        }),
        PlaceCheck::Allowed,
        "外甲板不受内甲板限高影响"
    );
    assert_eq!(
        shape.check_place(Cell { u: 5, h: 0, s: 30 }),
        PlaceCheck::NotBuildable
    );
    assert_eq!(
        shape.check_place(Cell { u: 5, h: -4, s: 10 }),
        PlaceCheck::NotBuildable
    );

    // 预览视图 SpaceView 与放置规则一致，且拆除不受限高拦截。
    let mut reg = Registry::new();
    let stone = reg.register(BlockDef::solid("base:stone", 0)).unwrap();
    let mut spaces = Spaces::new();
    let key = spaces.create(Wrap::new(shape.along(), shape.around()));
    let sp = spaces.get_mut(key).unwrap();
    sp.set(BlockPos::new(5, h_max, 10), stone);
    assert_eq!(ring_shape_of(sp), shape);
    let view = SpaceView::new(sp, &reg, mw_space::Grid::Ring(shape), Vec3::ZERO);
    assert_eq!(
        view.check_place(glam::IVec3::new(5, h_max - 1, 10)),
        PlaceCheck::Allowed
    );
    assert_eq!(
        view.check_place(glam::IVec3::new(5, h_max, 10)),
        PlaceCheck::OverHeight { max_height: h_max }
    );
    assert!(mw_player::VoxelView::in_bounds(
        &view,
        glam::IVec3::new(5, h_max - 1, 10)
    ));
    assert!(!mw_player::VoxelView::in_bounds(
        &view,
        glam::IVec3::new(5, h_max, 10)
    ));
    assert!(
        mw_player::VoxelView::break_seconds(&view, glam::IVec3::new(5, h_max, 10)).is_some(),
        "旧超高方块仍可挖除"
    );
    assert_ne!(BlockId(0), stone);

    // 空间进出径向余量足够登楼到 H_max 并起跳不脱离。
    assert!(shape.field_enter() >= f64::from(h_max) + 2.0);
    assert!(shape.field_leave() >= f64::from(h_max) + 4.0);
    assert!(shape.field_leave() > shape.field_enter());
    assert_eq!(RingShape::legacy().field_enter(), mw_ring::FIELD_ENTER);
    assert_eq!(RingShape::legacy().field_leave(), mw_ring::FIELD_LEAVE);
}
