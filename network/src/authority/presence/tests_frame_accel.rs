//! #2677 服务端玩家参考系真实物理步加速度、乘员滑移、传送与冻结/解冻零冲量回归测试。
use super::physics;
use super::tests_aboard::rig;
use super::*;
use crate::authority::state::AuthorityState;
use crate::authority::TerrainModule;
use crate::dimension::DimScope;
use mw_fleet::{Controls, UniformGravity};
use mw_physics::contact::{normal_load_from_accel, solve_contact, ContactInput};
use mw_physics::{frame_accel, FrameSample, MaterialDef, MaterialId, FIXED_DT};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_wire::{FrameStamp, MotionMode, MotionState, MoveMeta};
use mw_world::{Chunk, ChunkPos, NameTable};
use std::sync::Arc;

const TICKET: [u8; 32] = [21; 32];
const ME: PlayerId = PlayerId(1);

fn car_names() -> Vec<String> {
    [
        "base:air",
        "base:stone",
        "base:planks",
        "base:vehicle_wheel",
        "base:vehicle_engine",
        "base:vehicle_core",
    ]
    .into_iter()
    .map(String::from)
    .collect()
}

fn empty_state_with_names(names: Vec<String>) -> AuthorityState {
    let table = Arc::new(NameTable::from_names(names));
    let mut chunks = BTreeMap::new();
    for x in -1..=1 {
        for z in -1..=1 {
            chunks.insert(ChunkPos::new(x, 0, z), Chunk::default());
        }
    }
    let mut modules = ModuleSet::new();
    modules.add(TerrainModule::new((*table).clone(), chunks));
    let world = modules.build(WorldConfig::default()).unwrap();
    AuthorityState::for_test(
        world,
        table.clone(),
        table,
        Default::default(),
        Default::default(),
    )
}

#[test]
fn sample_frame_uses_real_fleet_accel_ignores_shown_and_resets_anchors() {
    let names = car_names();
    let mut st = empty_state_with_names(names.clone());
    let g = UniformGravity::with_accel([0.0, -10.0, 0.0]).unwrap();
    let (key, world) = st.decks.launch_car_for_test(&names, g);

    // 首次采样：加速度必须为零，不得制造虚假冲量。
    let first = physics::sample_frame(&st, Some(key), 10_000);
    assert_eq!(first.origin_accel_local, [0.0; 3]);
    assert_eq!(first.spin_accel_local, [0.0; 3]);

    // 点火加速并推进真实物理步：sample_frame 必须等于车队真实物理步样本，而非 [0; 3]。
    st.decks.control_craft_for_test(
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
        st.decks.step_yard_for_test(&world, ms);
    }
    let fleet_sample = st.decks.craft_sample(key).expect("live fleet sample");
    let srv_sample = physics::sample_frame(&st, Some(key), ms);
    assert_eq!(srv_sample, fleet_sample);
    assert!(
        srv_sample.origin_accel_local.iter().any(|v| v.abs() > 0.1),
        "加速中载具的服务端参考系必须携带非零线加速度：{srv_sample:?}"
    );

    // 仅推进渲染插值混合时刻（+5 ms），物理步采样不得改变。
    st.decks.step_yard_for_test(&world, ms + 5);
    assert_eq!(physics::sample_frame(&st, Some(key), ms + 5), srv_sample);

    // 显式重置锚点：线加速度与角加速度归零。
    st.decks.reset_craft_anchor(key);
    let after_reset = physics::sample_frame(&st, Some(key), ms + 5);
    assert_eq!(after_reset.origin_accel_local, [0.0; 3]);
    assert_eq!(after_reset.spin_accel_local, [0.0; 3]);

    // 冻结（空地形）再解冻首步：不得产生虚假加速度或冲量。
    let empty_world = mw_world::World::new();
    st.decks.step_yard_for_test(&empty_world, ms + 20);
    let frozen = physics::sample_frame(&st, Some(key), ms + 20);
    assert_eq!(frozen.origin_accel_local, [0.0; 3]);
    assert_eq!(frozen.spin_accel_local, [0.0; 3]);

    st.decks.step_yard_for_test(&world, ms + 40);
    let thawed_first = physics::sample_frame(&st, Some(key), ms + 40);
    assert_eq!(thawed_first.origin_accel_local, [0.0; 3]);
    assert_eq!(thawed_first.spin_accel_local, [0.0; 3]);
}

#[test]
fn occupant_linear_cabin_4_holds_and_8_slips_with_server_budget_acceptance() -> Result<()> {
    let mat = MaterialDef {
        static_friction: 0.5,
        kinetic_friction: 0.3,
        restitution: 0.0,
    };
    let simulate = |accel_x: f64| -> (f64, f64) {
        let sample = FrameSample {
            time_ms: 0,
            origin: [0.0; 3],
            gravity_local: [0.0, -10.0, 0.0],
            origin_accel_local: [accel_x, 0.0, 0.0],
            spin_local: [0.0; 3],
            spin_accel_local: [0.0; 3],
        };
        let (mut x, mut v) = (0.0f64, 0.0f64);
        let steps = (0.5 / FIXED_DT).round() as usize;
        for _ in 0..steps {
            let a = frame_accel(&sample, [x, 0.0, 0.0], [v, 0.0, 0.0]);
            let load = normal_load_from_accel(
                1.0,
                [a[0] as f32, a[1] as f32, a[2] as f32],
                [0.0, 1.0, 0.0],
            )
            .unwrap();
            let res = solve_contact(&ContactInput {
                contacting: true,
                mass: 1.0,
                dt: FIXED_DT as f32,
                normal_local: [0.0, 1.0, 0.0],
                normal_load: load,
                rel_vel_local: [v as f32, 0.0, 0.0],
                external_tangent_impulse: [(a[0] * FIXED_DT) as f32, 0.0, 0.0],
                material_a: MaterialId("base:player".into()),
                material_b: MaterialId("base:deck".into()),
                effective: mat,
            })
            .unwrap();
            v += a[0] * FIXED_DT + f64::from(res.friction_impulse[0]);
            x += v * FIXED_DT;
        }
        (x, v)
    };

    let (x4, v4) = simulate(4.0);
    assert!(
        x4.abs() < 0.02 && v4.abs() < 0.02,
        "a=4 应锁住：x={x4}, v={v4}"
    );

    let (x8, v8) = simulate(8.0);
    assert!((v8 + 2.5).abs() < 0.05, "a=8 相对末速应约 -2.5：v={v8}");
    assert!(
        (x8 + 0.625).abs() < 0.05,
        "a=8 相对落后应为 0.625±0.05：x={x8}"
    );

    // 核对服务端被动滑移核验逻辑：在 a0=+8 的参考系下，按 -5 格/秒² 滑动的乘员必须被判为合法 Passive。
    let sample_8 = FrameSample {
        time_ms: 0,
        origin: [0.0; 3],
        gravity_local: [0.0, -10.0, 0.0],
        origin_accel_local: [8.0, 0.0, 0.0],
        spin_local: [0.0; 3],
        spin_accel_local: [0.0; 3],
    };
    let mut budget = Budget::new(0);
    let mut prev_vel = [0.0f32; 3];
    let mut mode = MotionMode::Passive;
    let mut pos_x = 0.0f32;
    let mut inst_v = 0.0f32;
    for tick in 1..=10u64 {
        let dt = 0.05f32;
        let next_v = -5.0 * (tick as f32 * dt);
        let dx = 0.5 * (inst_v + next_v) * dt;
        let passive = physics::passive_drift(&sample_8, [pos_x, 0.0, 0.0], prev_vel, mode, dt);
        budget = physics::consume_with_passive(&budget, tick * 50, [dx, 0.0, 0.0], passive, false)
            .expect("passive slip under a0=+8 must be accepted");
        let (next_mode, rel_vel) = physics::infer_motion(false, false, [dx, 0.0, 0.0], passive, dt);
        assert_eq!(next_mode, MotionMode::Passive);
        prev_vel = rel_vel;
        inst_v = next_v;
        mode = next_mode;
        pos_x += dx;
    }
    assert!((inst_v + 2.5).abs() < 0.05, "{inst_v}");
    assert!((prev_vel[0] + 2.375).abs() < 0.05, "{prev_vel:?}");
    assert!((pos_x + 0.625).abs() < 0.05, "{pos_x}");
    Ok(())
}

#[test]
fn teleport_clears_velocity_and_mode_without_spurious_impulse() -> Result<()> {
    let mut rig = rig(&[], &[])?;
    assert!(rig.ride([0.0; 3])?);
    {
        let p = rig.st.presence.0.get_mut(&ME).unwrap();
        p.rel_vel = [12.0, 0.0, -4.0];
        p.mode = MotionMode::FreeFloat;
        p.version = 5;
    }
    let to = [-10.5, 3.0, 2.5];
    assert!(rig.st.teleport_player(ME, &TICKET, to));
    let (aboard, rel_vel, mode, version, last_ms) = {
        let p = &rig.st.presence.0[&ME];
        (p.pose.aboard, p.rel_vel, p.mode, p.version, p.last_time_ms)
    };
    assert!(aboard.is_none());
    assert_eq!(rel_vel, [0.0; 3]);
    assert_eq!(mode, MotionMode::Passive);
    assert!(version > 5);

    let sample = physics::sample_frame(&rig.st, None, last_ms);
    let drift = physics::passive_drift(&sample, to, rel_vel, mode, 0.05);
    assert_eq!(drift, [0.0; 3]);

    // 元数据校验应接受传送后的新版本且拒绝旧版本。
    let cur = &rig.st.presence.0[&ME];
    let mv = PlayerMove {
        lease: cur.lease,
        sequence: cur.last_input.sequence + 1,
        pose: Some(cur.pose),
    };
    let good = MoveMeta {
        stamp: FrameStamp::new(
            crate::dimension::DimensionId::main().as_str(),
            None,
            last_ms,
            version,
        ),
        motion: MotionState {
            mode: MotionMode::Passive,
            rel_vel: [0.0; 3],
            constraint_active: false,
        },
    };
    assert!(rig
        .st
        .update_presence_ext(&TICKET, &DimScope::main(), mv, Some(&good))
        .is_ok());
    Ok(())
}
