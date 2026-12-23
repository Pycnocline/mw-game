//! #2677 服务端附着空间掉落物参考系加速度、旋转站欧拉项与锚点重置测试。
use super::block_table::BlockTable;
use super::decks::Decks;
use super::drop_space::ServerSpaceDrops;
use mw_fleet::{Controls, UniformGravity};
use mw_mod_drops::{
    DropEnv, DropLocation, DropsSnapshot, Field, HostDrops, SpaceResolver, DROPS_ID,
};
use mw_motion::{Drive, Quat, Seat, Time};
use mw_physics::{drive_deriv, FrameSample, MaterialDef, MaterialId};
use mw_runtime::{ModuleSet, RawCmd, WorldConfig};
use mw_space_walk::Ring;
use mw_world::{BlockPos, NameTable};
use std::f64::consts::TAU;
use std::sync::Arc;

const DROP_RADIUS: f32 = 0.125;

struct DeckField {
    mat: MaterialDef,
    wall_x: Option<i32>,
}

impl Field for DeckField {
    fn solid(&self, cell: [i32; 3]) -> bool {
        match self.wall_x {
            Some(wx) => cell[0] >= wx,
            None => cell[1] <= -1,
        }
    }

    fn wet(&self, _cell: [i32; 3]) -> bool {
        false
    }

    fn flow(&self, _cell: [i32; 3]) -> [f32; 2] {
        [0.0; 2]
    }

    fn material_id(&self, _cell: [i32; 3]) -> MaterialId {
        MaterialId("base:test_deck".into())
    }

    fn material(&self, _cell: [i32; 3]) -> MaterialDef {
        self.mat
    }
}

/// 将 `ServerSpaceDrops`（或显式样本）与测试摩擦面组合，经真实 `DropsSystem` 120 Hz 推进。
struct FixedSampleResolver {
    sample: FrameSample,
    mat: MaterialDef,
    wall_x: Option<i32>,
}

impl SpaceResolver for FixedSampleResolver {
    fn resolve(&self, _loc: &DropLocation, _now_ms: u64) -> Option<(Arc<dyn Field>, DropEnv)> {
        let field = Arc::new(DeckField {
            mat: self.mat,
            wall_x: self.wall_x,
        });
        let env = DropEnv::vacuum(self.sample)
            .with_drop_material(MaterialId("base:drop_test".into()), self.mat);
        Some((field, env))
    }
}

fn step_drop_in_env(
    sample: FrameSample,
    mat: MaterialDef,
    wall_x: Option<i32>,
    pos_mm: [i32; 3],
    ticks_50ms: usize,
) -> ([f32; 3], [f32; 3]) {
    let mut modules = ModuleSet::new();
    modules.add(
        HostDrops::new(true, None).with_space_resolver(Arc::new(FixedSampleResolver {
            sample,
            mat,
            wall_x,
        })),
    );
    let mut world = modules
        .build(WorldConfig {
            tick_ms: 50,
            threads: 1,
            ..Default::default()
        })
        .unwrap();
    let payload = format!(
        "spawn_in {} {} {} 0 0 0 0 1 0 base:overworld 1 42 space:42",
        pos_mm[0], pos_mm[1], pos_mm[2]
    );
    world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: 1,
            expected_revision: 0,
            payload: payload.into_bytes(),
        })
        .unwrap();
    for _ in 0..ticks_50ms {
        world.advance(50).unwrap();
    }
    let snap = world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
    let d = &snap.drops[0];
    (d.pos, d.vel)
}

fn car_table() -> (Vec<String>, Arc<BlockTable>) {
    let names: Vec<String> = [
        "base:air",
        "base:stone",
        "base:planks",
        "base:vehicle_wheel",
        "base:vehicle_engine",
        "base:vehicle_core",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    let table_names = NameTable::from_names(names.clone());
    let items = mw_sandbox::builtin().unwrap().0;
    let table = Arc::new(BlockTable::build(table_names.names(), &items).unwrap());
    (names, table)
}

#[test]
fn server_space_drops_forwards_real_craft_accel_and_resets_cleanly() {
    let (names, table) = car_table();
    let mut decks = Decks::default();
    let g = UniformGravity::with_accel([0.0, -10.0, 0.0]).unwrap();
    let (key, world) = decks.launch_car_for_test(&names, g);
    let resolver = ServerSpaceDrops::default();
    let loc = DropLocation::in_space("base:overworld", key);

    // 首次采样：加速度为零。
    resolver.sync("base:overworld", &decks, &table, 10_000, [loc.clone()]);
    let (_, env0) = resolver.resolve(&loc, 10_000).expect("resolved first");
    assert_eq!(env0.frame.origin_accel_local, [0.0; 3]);
    assert_eq!(env0.frame.spin_accel_local, [0.0; 3]);

    // 加速推进真实物理步，验证 resolve 携带真实的非零线加速度（不读 shown 插值）。
    decks.control_craft_for_test(
        key,
        Controls {
            throttle: 1.0,
            brake: false,
            manned: true,
            ..Controls::default()
        },
    );
    let mut ms = 10_000u64;
    for _ in 0..40 {
        ms += 20;
        decks.step_yard_for_test(&world, ms);
    }
    let expected = decks.craft_sample(key).expect("fleet sample");
    assert!(expected.origin_accel_local.iter().any(|v| v.abs() > 0.1));
    resolver.sync("base:overworld", &decks, &table, ms, [loc.clone()]);
    let (_, env1) = resolver.resolve(&loc, ms).expect("resolved accelerating");
    assert_eq!(env1.frame, expected);

    // 仅推进渲染插值时刻：同步后仍与真实物理步样本一致。
    decks.step_yard_for_test(&world, ms + 5);
    resolver.sync("base:overworld", &decks, &table, ms + 5, [loc.clone()]);
    let (_, env_mid) = resolver.resolve(&loc, ms + 5).expect("resolved mid");
    assert_eq!(env_mid.frame, expected);

    // 重置锚点：同步后线/角加速度归零。
    decks.reset_craft_anchor(key);
    resolver.sync("base:overworld", &decks, &table, ms + 5, [loc.clone()]);
    let (_, env_reset) = resolver.resolve(&loc, ms + 5).expect("resolved reset");
    assert_eq!(env_reset.frame.origin_accel_local, [0.0; 3]);
    assert_eq!(env_reset.frame.spin_accel_local, [0.0; 3]);

    // 冻结再解冻首步：同步后零虚假加速度。
    let empty_world = mw_world::World::new();
    decks.step_yard_for_test(&empty_world, ms + 20);
    resolver.sync("base:overworld", &decks, &table, ms + 20, [loc.clone()]);
    let (_, env_frozen) = resolver.resolve(&loc, ms + 20).expect("resolved frozen");
    assert_eq!(env_frozen.frame.origin_accel_local, [0.0; 3]);

    decks.step_yard_for_test(&world, ms + 40);
    resolver.sync("base:overworld", &decks, &table, ms + 40, [loc.clone()]);
    let (_, env_thaw) = resolver.resolve(&loc, ms + 40).expect("resolved thawed");
    assert_eq!(env_thaw.frame.origin_accel_local, [0.0; 3]);

    // 移除空间列表后再同步：resolve 必须返回 None。
    resolver.sync("base:overworld", &decks, &table, ms + 60, []);
    assert!(resolver.resolve(&loc, ms + 60).is_none());
}

#[test]
fn server_space_drops_linear_cabin_4_holds_and_8_slips() {
    let mat = MaterialDef {
        static_friction: 0.5,
        kinetic_friction: 0.3,
        restitution: 0.0,
    };
    let sample = |ax: f64| FrameSample {
        time_ms: 0,
        origin: [0.0; 3],
        gravity_local: [0.0, -10.0, 0.0],
        origin_accel_local: [ax, 0.0, 0.0],
        spin_local: [0.0; 3],
        spin_accel_local: [0.0; 3],
    };
    let (p4, v4) = step_drop_in_env(sample(4.0), mat, None, [500, 125, 500], 10);
    assert!(
        (p4[0] - 0.5).abs() < 0.02 && v4[0].abs() < 0.02,
        "a=4 应跟随：pos={p4:?}, vel={v4:?}"
    );
    let (p8, v8) = step_drop_in_env(sample(8.0), mat, None, [500, 125, 500], 10);
    assert!(
        (v8[0] + 2.5).abs() < 0.05,
        "a=8 相对速度应约 -2.5：vel={v8:?}"
    );
    assert!(
        ((p8[0] - 0.5) + 0.625).abs() < 0.05,
        "a=8 落后应为 0.625±0.05：pos={p8:?}"
    );
}

#[test]
fn server_space_drops_rotating_ring_forwards_analytical_euler_accel() {
    let (_, table) = car_table();
    let mut decks = Decks::default();
    let drive = Drive::steady(0, 0.0, 0.0).retarget(0, 1.0 / 60.0, 10_000);
    let ring = Ring {
        seat: Seat {
            at: [0.0, 100.0, 0.0],
            turn: Quat::IDENTITY,
        },
        drive,
    };
    let key = decks.add_ring(ring, &[(BlockPos::new(0, 0, 0), mw_world::BlockId(1))]);
    let loc = DropLocation::in_space("base:overworld", key);
    let resolver = ServerSpaceDrops::default();
    resolver.sync("base:overworld", &decks, &table, 1_000, [loc.clone()]);

    // 在变速段内多个时刻校验 ServerSpaceDrops::resolve 输出解析角加速度（非 [0; 3]）。
    for ms in [2_500u64, 5_000, 7_500] {
        let (_, env) = resolver.resolve(&loc, ms).expect("ring resolved");
        let (_, rev_s, rev_s2) = drive_deriv(&drive, Time::from_ms(ms as i64));
        assert!(rev_s2.abs() > 1e-4, "应处于非零角加速段");
        let expected_w_z = rev_s * TAU;
        let expected_a_z = rev_s2 * TAU;
        assert!((env.frame.spin_local[2] - expected_w_z).abs() < 1e-6);
        assert!((env.frame.spin_accel_local[2] - expected_a_z).abs() < 1e-6);
    }

    // 半径 R=50、α=0.01 rad/s²、ω=0.2 rad/s（离心 N/m=2.0），切向欧拉加速度 0.5：
    // μs=0.4（上限 0.8 >= 0.5）可跟随；μs=0.1（上限 0.2 < 0.5）打滑。
    let sample = FrameSample {
        time_ms: 0,
        origin: [0.0; 3],
        gravity_local: [0.0; 3],
        origin_accel_local: [0.0; 3],
        spin_local: [0.0, 0.0, 0.2],
        spin_accel_local: [0.0, 0.0, 0.01],
    };
    let x_mm = ((50.0 - DROP_RADIUS - 0.001) * 1000.0).round() as i32;
    let hold_mat = MaterialDef {
        static_friction: 0.4,
        kinetic_friction: 0.2,
        restitution: 0.0,
    };
    let (p_hold, v_hold) = step_drop_in_env(sample, hold_mat, Some(50), [x_mm, 0, 0], 5);
    assert!(
        p_hold[1].abs() < 1e-4 && v_hold[1].abs() < 1e-4,
        "μs=0.4 应跟随旋转站：pos={p_hold:?}, vel={v_hold:?}"
    );
    let slip_mat = MaterialDef {
        static_friction: 0.1,
        kinetic_friction: 0.05,
        restitution: 0.0,
    };
    let (p_slip, v_slip) = step_drop_in_env(sample, slip_mat, Some(50), [x_mm, 0, 0], 5);
    assert!(
        p_slip[1] < -0.005 && v_slip[1] < -0.05,
        "μs=0.1 应受欧拉加速度 0.5 打滑：pos={p_slip:?}, vel={v_slip:?}"
    );

    // 移除大环后再同步：resolve 必须返回 None。
    resolver.sync("base:overworld", &decks, &table, 8_000, []);
    assert!(resolver.resolve(&loc, 8_000).is_none());
}
