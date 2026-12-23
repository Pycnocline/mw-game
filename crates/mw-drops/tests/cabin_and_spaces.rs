//! #2485 掉落物统一物理验收测试（下）：直线舱加减速与穿墙防护、多空间隔离、v3 字节往返与帧率无关性。

use mw_coord::{coord, Coord};
use mw_drops::{
    DropEnv, DropLocation, Drops, Field, FrameSample, MaterialDef, MaterialId,
    MaterialPairOverride, RADIUS,
};
use mw_physics::{StepClock, FIXED_DT};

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

struct Cabin {
    floor_y: i32,
    wall_x: i32,
    surface_mat: MaterialDef,
}

impl Field for Cabin {
    fn solid(&self, c: [Coord; 3]) -> bool {
        c[1] < coord(self.floor_y) || c[0] >= coord(self.wall_x) || c[0] <= coord(-self.wall_x)
    }
    fn wet(&self, _: [Coord; 3]) -> bool {
        false
    }
    fn flow(&self, _: [Coord; 3]) -> [f32; 2] {
        [0.0; 2]
    }
    fn material_id(&self, _: [Coord; 3]) -> MaterialId {
        MaterialId("test:cabin_floor".to_owned())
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
fn linear_cabin_hold_lag_thrust_off_and_wall_no_tunneling() {
    let m = mat(0.5, 0.3);
    let cabin = Cabin {
        floor_y: 0,
        wall_x: 10,
        surface_mat: m,
    };
    let run_accel = |ax: f64| -> (f64, f64) {
        let mut d = Drops::new();
        let frame = FrameSample {
            time_ms: 0,
            origin: [0.0; 3],
            gravity_local: [0.0, -10.0, 0.0],
            origin_accel_local: [ax, 0.0, 0.0],
            spin_local: [0.0; 3],
            spin_accel_local: [0.0; 3],
        };
        let env = exact_env(frame, m, "test:cabin_floor");
        let id = d.spawn([0.0, RADIUS, 0.5], [0.0; 3], 1, 1, 0.0).unwrap();
        for _ in 0..60 {
            d.tick_with_env(FIXED_DT as f32, &env, &cabin, &stack_64);
        }
        let it = d.get(id).unwrap();
        (f64::from(it.pos[0]), f64::from(it.vel[0]))
    };

    let (hold_x, hold_v) = run_accel(4.0);
    assert!(hold_x.abs() < 1e-5 && hold_v.abs() < 1e-5);

    let (slip_x, slip_v) = run_accel(8.0);
    assert!(
        (slip_x - (-0.625)).abs() <= 0.05,
        "加速 8 半秒应落后 -0.625 ± 0.05，实际={slip_x}"
    );
    assert!(
        (slip_v - (-2.5)).abs() <= 0.05,
        "速度应接近 -2.5，实际={slip_v}"
    );

    let mut coast = Drops::new();
    let zero_env = DropEnv::vacuum(FrameSample::stationary(0, [0.0; 3]));
    let cid = coast
        .spawn([0.0, 5.0, 0.5], [3.5, 0.0, -1.2], 1, 1, 0.0)
        .unwrap();
    for _ in 0..120 {
        coast.tick_with_env(FIXED_DT as f32, &zero_env, &cabin, &stack_64);
    }
    assert_eq!(coast.get(cid).unwrap().vel, [3.5, 0.0, -1.2]);

    let mut wall_hit = Drops::new();
    let wid = wall_hit
        .spawn([8.0, 5.0, 0.5], [40.0, 0.0, 0.0], 1, 1, 0.0)
        .unwrap();
    for _ in 0..20 {
        wall_hit.tick_with_env(FIXED_DT as f32, &zero_env, &cabin, &stack_64);
    }
    let stopped = wall_hit.get(wid).unwrap();
    assert!(
        stopped.pos[0] <= 10.0 - RADIUS && stopped.pos[0] > 9.8,
        "应停在舱壁内侧且不穿墙：{}",
        stopped.pos[0]
    );
    assert_eq!(stopped.vel[0], 0.0);
}

#[test]
fn spaces_stay_isolated_merge_when_together_keep_metadata_and_roundtrip_v3() {
    let mut d = Drops::new();
    let s1 = DropLocation::in_space("base:overworld", 1);
    let s2 = DropLocation::in_space("base:overworld", 2);
    let a = d
        .spawn_with_in(s1.clone(), [0.5, 1.0, 0.5], [0.0; 3], 7, 0, 3, 0.0)
        .unwrap();
    let b = d
        .spawn_with_in(s2.clone(), [0.5, 1.0, 0.5], [0.0; 3], 7, 0, 4, 0.0)
        .unwrap();
    let c = d
        .spawn_with_in(s1.clone(), [0.5, 1.0, 0.5], [0.0; 3], 7, 99, 2, 0.0)
        .unwrap();

    let empty = Cabin {
        floor_y: -10,
        wall_x: 100,
        surface_mat: mat(0.9, 0.75),
    };
    d.tick(FIXED_DT as f32, &empty, &stack_64);
    assert_eq!(d.len(), 3);
    assert_eq!(d.get(a).unwrap().count, 3);
    assert_eq!(d.get(b).unwrap().count, 4);
    assert_eq!(d.get(c).unwrap().count, 2);

    let got_ow = d.collect([0.5, 1.0, 0.5], 0.05, &mut |_, _| 0);
    assert!(got_ow.is_empty());
    assert_eq!(d.len(), 3);

    let bytes = d.to_bytes();
    assert_eq!(&bytes[..4], &3u32.to_le_bytes());
    let mut back = Drops::new();
    back.restore(&bytes).unwrap();
    assert_eq!(back.location_of(a), s1);
    assert_eq!(back.location_of(b), s2);
    assert_eq!(back.data_of(c), 99);

    d.set_location(b, s1.clone());
    d.tick(FIXED_DT as f32, &empty, &stack_64);
    assert_eq!(d.len(), 2);
    assert_eq!(d.get(a).unwrap().count, 7);
    assert!(d.get(b).is_none(), "被吸收的堆应移除且清理归属记录");
    assert_eq!(d.get(c).unwrap().count, 2);
    assert_eq!(d.data_of(c), 99);
}

#[test]
fn observation_rates_produce_identical_physics_state() {
    let run_obs = |obs_hz: u64| -> Vec<u8> {
        let mut d = Drops::new();
        d.spawn([0.5, 10.0, 0.5], [2.0, 0.0, 0.0], 3, 5, 0.5);
        let field = Cabin {
            floor_y: 0,
            wall_x: 100,
            surface_mat: mat(0.9, 0.75),
        };
        let mut clock = StepClock::new(0);
        let total_ms = 1_000u64;
        let mut frame = 0u64;
        while clock.time_ms() < total_ms {
            frame += 1;
            let target_ms = ((frame * 1000) / obs_hz).min(total_ms);
            let steps = clock.step_to_ms(target_ms);
            for _ in 0..steps {
                d.tick(FIXED_DT as f32, &field, &stack_64);
            }
        }
        d.to_bytes()
    };
    let r30 = run_obs(30);
    let r60 = run_obs(60);
    let r144 = run_obs(144);
    assert_eq!(r30, r60);
    assert_eq!(r60, r144);
}
