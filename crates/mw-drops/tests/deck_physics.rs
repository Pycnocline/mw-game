//! #2485 掉落物统一物理验收测试（上）：平台落地、水流、匀速甲板滑行与旋转内壁脱离速度。

use mw_coord::{coord, Coord};
use mw_drops::{
    corotating_tangent_vel, enter_from_outer_vel, release_throw_vel_outer, release_to_outer_vel,
    DropEnv, Drops, Field, FrameSample, MaterialDef, MaterialId, MaterialPairOverride, RADIUS,
};
use mw_physics::FIXED_DT;

fn stack_64(_: u32) -> u32 {
    64
}

fn mat(s: f32, k: f32) -> MaterialDef {
    MaterialDef {
        static_friction: s,
        kinetic_friction: k,
        restitution: 0.0,
    }
}

struct Platform {
    has_top: bool,
    top_y: i32,
    floor_y: i32,
    water_y: Option<i32>,
    flow: [f32; 2],
    surface_mat: MaterialDef,
    surface_id: &'static str,
}

impl Platform {
    fn flat(floor_y: i32, surface_mat: MaterialDef) -> Self {
        Self {
            has_top: false,
            top_y: floor_y,
            floor_y,
            water_y: None,
            flow: [0.0; 2],
            surface_mat,
            surface_id: "test:deck",
        }
    }
}

impl Field for Platform {
    fn solid(&self, c: [Coord; 3]) -> bool {
        c[1] < coord(self.floor_y)
            || (self.has_top && c[1] == coord(self.top_y - 1) && c[0].abs() <= 2)
    }
    fn wet(&self, c: [Coord; 3]) -> bool {
        self.water_y.is_some_and(|y| c[1] == coord(y))
    }
    fn flow(&self, _: [Coord; 3]) -> [f32; 2] {
        self.flow
    }
    fn material_id(&self, _: [Coord; 3]) -> MaterialId {
        MaterialId(self.surface_id.to_owned())
    }
    fn material(&self, _: [Coord; 3]) -> MaterialDef {
        self.surface_mat
    }
}

struct CylinderWall {
    wall_x: i32,
    surface_mat: MaterialDef,
}

impl Field for CylinderWall {
    fn solid(&self, c: [Coord; 3]) -> bool {
        c[0] >= coord(self.wall_x)
    }
    fn wet(&self, _: [Coord; 3]) -> bool {
        false
    }
    fn flow(&self, _: [Coord; 3]) -> [f32; 2] {
        [0.0; 2]
    }
    fn material_id(&self, _: [Coord; 3]) -> MaterialId {
        MaterialId("test:hull".to_owned())
    }
    fn material(&self, _: [Coord; 3]) -> MaterialDef {
        self.surface_mat
    }
}

fn exact_env(frame: FrameSample, effective: MaterialDef, surface_id: &str) -> DropEnv {
    let drop_id = MaterialId("base:drop".to_owned());
    let ov = MaterialPairOverride {
        pair: (drop_id.clone(), MaterialId(surface_id.to_owned())),
        effective,
        source_pack: "test".to_owned(),
    };
    DropEnv::vacuum(frame)
        .with_drop_material(drop_id, effective)
        .with_overrides(vec![ov])
}

#[test]
fn platform_landing_support_removal_and_water_flow() {
    let mut d = Drops::new();
    let mut field = Platform {
        has_top: true,
        top_y: 12,
        floor_y: 4,
        water_y: None,
        flow: [0.0; 2],
        surface_mat: mat(0.9, 0.75),
        surface_id: "base:plain",
    };
    let id = d.spawn([0.5, 15.0, 0.5], [0.0; 3], 1, 2, 0.0).unwrap();
    let dt = FIXED_DT as f32;
    for _ in 0..180 {
        d.tick(dt, &field, &stack_64);
    }
    let landed = d.get(id).unwrap();
    assert!(
        (landed.pos[1] - RADIUS - 12.0).abs() < 1e-4,
        "物品底面应精确停在 Y=12，实际底面={}",
        landed.pos[1] - RADIUS
    );
    assert_eq!(landed.vel[1], 0.0);

    // 拆掉平台支撑后继续下落到 Y=4 真实表面。
    field.has_top = false;
    for _ in 0..180 {
        d.tick(dt, &field, &stack_64);
    }
    let dropped = d.get(id).unwrap();
    assert!(
        (dropped.pos[1] - RADIUS - 4.0).abs() < 1e-4,
        "拆掉支撑后应落在 Y=4，实际底面={}",
        dropped.pos[1] - RADIUS
    );

    // 置入水流后受流推动并上浮。
    field.water_y = Some(4);
    field.flow = [1.5, 0.0];
    let x_before = dropped.pos[0];
    for _ in 0..120 {
        d.tick(dt, &field, &stack_64);
    }
    let drifted = d.get(id).unwrap();
    assert!(
        drifted.pos[0] > x_before + 0.8,
        "水流应推动物品：before={x_before}, after={}",
        drifted.pos[0]
    );
}

#[test]
fn stationary_and_uniform_deck_slide_match_2482_and_material_swap() {
    let slide = |deck_vx: f64, mu_k: f32, steps: usize| -> (f64, f64) {
        let mut d = Drops::new();
        let m = mat(mu_k.max(0.4), mu_k);
        let field = Platform::flat(0, m);
        let frame = FrameSample::stationary(0, [0.0, -10.0, 0.0]);
        let env = exact_env(frame, m, "test:deck");
        let id = d
            .spawn([0.0, RADIUS, 0.5], [4.0, 0.0, 0.0], 1, 1, 0.0)
            .unwrap();
        let dt = FIXED_DT as f32;
        for _ in 0..steps {
            d.tick_with_env(dt, &env, &field, &stack_64);
        }
        let s_rel = f64::from(d.get(id).unwrap().pos[0]);
        let s_outer = s_rel + deck_vx * (steps as f64 * FIXED_DT);
        (s_rel, s_outer)
    };

    let (s_stat, _) = slide(0.0, 0.4, 120);
    let (s_rel, s_outer) = slide(10.0, 0.4, 120);
    assert!(
        (s_stat - 2.0).abs() <= 0.05,
        "静止地面 2 格滑行误差超限：{s_stat}"
    );
    assert!(
        (s_rel - s_stat).abs() <= 1e-6,
        "匀速甲板相对滑行应与静止地面一致：{s_rel} vs {s_stat}"
    );
    assert!(
        (s_outer - 12.0).abs() <= 0.05,
        "匀速甲板外层位移应接近 12 格：{s_outer}"
    );

    // 同一求解器仅替换材质参数 μk=0.2（停稳时间 2 s = 240 步），滑行距离翻倍至 ~4 格。
    let (s_slick, _) = slide(0.0, 0.2, 240);
    assert!(
        (s_slick - 4.0).abs() <= 0.05,
        "替换材质 μk=0.2 后应滑行 4 格：{s_slick}"
    );
}

#[test]
fn rotating_inner_wall_release_keeps_exact_tangential_speed() {
    let radius = 50.0f64;
    let omega = 0.2f64;
    let spin = [0.0, 0.0, omega];
    let frame = FrameSample {
        time_ms: 0,
        origin: [0.0; 3],
        gravity_local: [0.0; 3],
        origin_accel_local: [0.0; 3],
        spin_local: spin,
        spin_accel_local: [0.0; 3],
    };
    let m = mat(0.9, 0.75);
    let env = exact_env(frame, m, "test:hull");
    let wall = CylinderWall {
        wall_x: 51,
        surface_mat: m,
    };
    let mut d = Drops::new();
    let id = d
        .spawn([51.0 - RADIUS, 0.0, 0.0], [0.0; 3], 1, 1, 0.0)
        .unwrap();
    for _ in 0..60 {
        d.tick_with_env(FIXED_DT as f32, &env, &wall, &stack_64);
    }
    let resting = d.get(id).unwrap();
    assert!(resting.vel[0].abs() < 1e-5 && resting.vel[1].abs() < 1e-5);

    let v_surf = corotating_tangent_vel(spin, [radius, 0.0, 0.0]);
    assert!((v_surf[1] - 10.0).abs() < 1e-9);
    let v_outer = release_to_outer_vel([0.0; 3], v_surf);
    assert!((v_outer[1] - 10.0).abs() < 1e-9);
    let v_back = enter_from_outer_vel(v_outer, v_surf);
    assert!(v_back.iter().all(|c| c.abs() < 1e-9));

    let outer_env = DropEnv::vacuum(FrameSample::stationary(0, [0.0; 3]));
    let empty = Platform::flat(-100, m);
    let mut free = Drops::new();
    let fid = free
        .spawn(
            [radius as f32, 0.0, 0.0],
            [v_outer[0] as f32, v_outer[1] as f32, v_outer[2] as f32],
            1,
            1,
            0.0,
        )
        .unwrap();
    for _ in 0..60 {
        free.tick_with_env(FIXED_DT as f32, &outer_env, &empty, &stack_64);
    }
    let after = free.get(fid).unwrap();
    assert!(
        (after.pos[1] - 5.0).abs() <= 0.05,
        "脱离后 0.5 s 切向位移应为 5 ± 0.05，实际={}",
        after.pos[1]
    );
}

#[test]
fn hand_release_radius_throw_and_midair_ring_stop_reverse() {
    let omega = 0.2f64;
    let hand_r = 48.0f64; // 实际出手点半径为 48 格，不能误套脚下甲板半径 50 格。
    let spin = [0.0, 0.0, omega];
    let hand_offset = [hand_r, 0.0, 0.0];

    // 静止站立抛掷：相对切向分量 0 / +5 / -5 -> 外层切向初速 9.6 / 14.6 / 4.6。
    for (dv_t, want_t) in [(0.0, 9.6), (5.0, 14.6), (-5.0, 4.6)] {
        let v0 = release_throw_vel_outer([0.0; 3], spin, hand_offset, [0.0; 3], [0.0, dv_t, 0.0]);
        assert!((v0[1] - want_t).abs() < 1e-9, "dv_t={dv_t}: got {}", v0[1]);
    }
    // 顺逆向跑动时抛掷，计入玩家相对速度 v_rel。
    for (v_rel_t, want_t) in [(3.0, 17.6), (-3.0, 11.6)] {
        let v0 = release_throw_vel_outer(
            [0.0; 3],
            spin,
            hand_offset,
            [0.0, v_rel_t, 0.0],
            [0.0, 5.0, 0.0],
        );
        assert!((v0[1] - want_t).abs() < 1e-9);
    }
    // 脱手后在空中按惯性系直线飞行，即使环中途停转或反转也不受拖曳。
    let v0 = release_throw_vel_outer([0.0; 3], spin, hand_offset, [0.0; 3], [-2.0, 5.0, 0.0]);
    let outer_env = DropEnv::vacuum(FrameSample::stationary(0, [0.0; 3]));
    let empty = Platform::flat(-100, mat(0.9, 0.75));
    let mut drops = Drops::new();
    let v0_f = [v0[0] as f32, v0[1] as f32, v0[2] as f32];
    let id = drops
        .spawn([hand_r as f32, 0.0, 0.0], v0_f, 1, 1, 0.0)
        .unwrap();
    for _ in 0..120 {
        drops.tick_with_env(FIXED_DT as f32, &outer_env, &empty, &stack_64);
    }
    let after = drops.get(id).unwrap();
    assert!((after.pos[0] - (hand_r as f32 - 2.0)).abs() < 1e-3);
    assert!((after.pos[1] - 14.6).abs() < 1e-2);
    assert!((after.vel[1] - 14.6).abs() < 1e-5);
}
