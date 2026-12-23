//! 附着空间与主世界单点上报的被动滑移单位一致性回归测试（#2642）。
use super::motion::Budget;
use super::physics::{consume_with_passive, infer_motion, passive_drift, sample_frame};
use super::*;
use crate::authority::{Aboard, TerrainModule};
use crate::dimension::DimScope;
use mw_ring::RingShape;
use mw_runtime::{ModuleSet, WorldConfig};
use mw_space::Grid;
use mw_wire::MotionMode;
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos, NameTable};
use std::sync::Arc;

const STONE: BlockId = BlockId(1);
const TICKET: [u8; 32] = [29; 32];
const ME: PlayerId = PlayerId(1);
const HORIZ_CAP: f32 = 22.0;
const MAX_CREDIT_S: f32 = 0.35;
const DIRS: [[f32; 2]; 4] = [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]];

struct WideRig {
    st: AuthorityState,
    lease: u64,
    sequence: u64,
    space: u32,
    start: [f32; 3],
    join_feet: [f32; 3],
}

fn wide_rig(with_ring: bool) -> Result<WideRig> {
    let mut chunks: BTreeMap<_, _> = (-10..=10)
        .flat_map(|x| (-2..=2).flat_map(move |y| (-10..=10).map(move |z| ChunkPos::new(x, y, z))))
        .map(|pos| (pos, Chunk::default()))
        .collect();
    let floor = BlockPos::new(0, 0, 0);
    chunks
        .get_mut(&floor.chunk())
        .unwrap()
        .set(floor.local(), STONE);
    let names = Arc::new(NameTable::from_names(vec![
        "base:air".into(),
        "base:stone".into(),
    ]));
    let positions: Vec<_> = chunks.keys().copied().collect();
    let mut modules = ModuleSet::new();
    modules.add(TerrainModule::new((*names).clone(), chunks));
    let world = modules.build(WorldConfig::default()).unwrap();
    let mut st = AuthorityState::for_test(
        world,
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    );
    for pos in positions {
        st.grants.grant(hash_ticket(&TICKET), ME, 1, pos)?;
    }
    let join = st.update_presence(&TICKET, &DimScope::main(), PlayerMove::default())?;
    let (mut space, mut start) = (0, [0.0; 3]);
    if with_ring {
        // 直接复用已通过全平台校验的 tests_aboard 大环摆放，避免重复计算环面变换。
        let base = super::tests_aboard::rig(&[], &[])?;
        let ring = base.st.decks.ring_def(base.space).unwrap();
        space = st.decks.add_ring(ring, &[]);
        start = base.start;
    }
    let mut rig = WideRig {
        st,
        lease: join.lease,
        sequence: 0,
        space,
        start,
        join_feet: join.pose.feet,
    };
    assert_eq!(rig.send(join.pose)?.feet, join.pose.feet);
    Ok(rig)
}

impl WideRig {
    fn wait(&mut self, ms: u64) {
        let end = self.st.world.now_ms() + ms;
        while self.st.world.now_ms() < end {
            self.st.step_world().unwrap();
        }
    }

    fn send(&mut self, pose: PlayerPose) -> Result<PlayerPose> {
        self.sequence += 1;
        let input = PlayerMove {
            lease: self.lease,
            sequence: self.sequence,
            pose: Some(pose),
        };
        Ok(self
            .st
            .update_presence(&TICKET, &DimScope::main(), input)?
            .pose)
    }

    fn step_to(&mut self, dir: [f32; 2], dist: f32, on_ring: bool) -> Result<(bool, PlayerPose)> {
        if !on_ring {
            let target = [
                self.join_feet[0] + dir[0] * dist,
                self.join_feet[1],
                self.join_feet[2] + dir[1] * dist,
            ];
            let kept = self.send(PlayerPose {
                feet: target,
                ..Default::default()
            })?;
            let ok =
                (kept.feet[0] - target[0]).abs() < 1e-4 && (kept.feet[2] - target[2]).abs() < 1e-4;
            return Ok((ok, kept));
        }
        let aboard = Aboard {
            space: self.space,
            feet: [
                self.start[0] + dir[0] * dist,
                self.start[1],
                self.start[2] + dir[1] * dist,
            ],
            ..Default::default()
        };
        let kept = self.send(PlayerPose {
            feet: [9999.0; 3],
            aboard: Some(aboard),
            ..Default::default()
        })?;
        let ok = kept.aboard.is_some_and(|a| {
            let near = Grid::Ring(RingShape::standard())
                .near(a.feet.map(f64::from), aboard.feet.map(f64::from));
            (0..3).all(|i| (near[i] - f64::from(aboard.feet[i])).abs() < 1e-4)
        });
        Ok((ok, kept))
    }
}

fn check_ramp_capped(on_ring: bool, dt_ms: u64, dir: [f32; 2], step_inc: f32) -> Result<()> {
    let label = if on_ring { "ring" } else { "overworld" };
    let mut rig = wide_rig(on_ring)?;
    if on_ring {
        let (ok, kept) = rig.step_to([1.0, 0.0], 0.0, true)?;
        assert!(ok, "board failed dt={dt_ms} dir={dir:?} kept={kept:?}");
    }
    let t0 = rig.st.world.now_ms();
    let (mut pos, mut step, mut rejected) = (0.0_f32, 0.0_f32, false);
    for _ in 0..(7_000 / dt_ms).max(1) {
        rig.wait(dt_ms);
        step += step_inc;
        let next = pos + step;
        let (accepted, _) = rig.step_to(dir, next, on_ring)?;
        let elapsed_s = (rig.st.world.now_ms() - t0) as f32 * 0.001;
        let max_d = HORIZ_CAP * (elapsed_s + MAX_CREDIT_S);
        if !accepted {
            rejected = true;
            break;
        }
        pos = next;
        assert!(
            pos <= max_d + 0.05,
            "{label} dt={dt_ms} dir={dir:?}: {pos:.3}>{max_d:.3}"
        );
    }
    assert!(
        rejected,
        "{label} dt={dt_ms} dir={dir:?} not rejected (pos={pos:.3})"
    );
    Ok(())
}

#[test]
fn infer_motion_uses_velocity_units_consistently() {
    for dt in [0.05_f32, 0.1, 0.2] {
        // 0.98 格/秒在 50ms 下位移仅 0.049 格，旧实现会误判为 Passive。
        let (mode, _) = infer_motion(false, false, [0.98 * dt, 0.0, 0.0], [0.0; 3], dt);
        assert_eq!(mode, MotionMode::Active, "horiz active dt={dt}");
        let (mode, _) = infer_motion(false, false, [0.0, 0.98 * dt, 0.0], [0.0; 3], dt);
        assert_eq!(mode, MotionMode::Active, "vert active dt={dt}");
        // 低于 VEL_EPS (0.05 格/秒) 的微小残差在不同间隔下均判为 Passive。
        let (mode, _) = infer_motion(false, false, [0.04 * dt, 0.0, 0.0], [0.0; 3], dt);
        assert_eq!(mode, MotionMode::Passive, "sub-eps dt={dt}");
        // 纯被动滑移（哪怕高速）保持 Passive；超出 VEL_EPS 速度阈值则转为 Active。
        let passive = [12.0 * dt, 0.0, -4.0 * dt];
        let (mode, vel) = infer_motion(false, false, passive, passive, dt);
        assert_eq!(mode, MotionMode::Passive, "pure passive dt={dt}");
        assert!((vel[0] - 12.0).abs() < 1e-3 && (vel[2] + 4.0).abs() < 1e-3);
        let fast = [passive[0] + 0.06 * dt, 0.0, passive[2]];
        let (mode, _) = infer_motion(false, false, fast, passive, dt);
        assert_eq!(mode, MotionMode::Active, "excess over passive dt={dt}");
    }
    // 零间隔 / 极小间隔 / 非有限间隔与 NaN 位移（失败关闭）。
    for dt in [0.0_f32, 1e-5, f32::NAN, f32::INFINITY] {
        let f = |w| infer_motion(false, false, w, [0.0; 3], dt);
        assert_eq!(f([0.0; 3]), (MotionMode::Passive, [0.0; 3]));
        assert_eq!(f([0.01, 0.0, 0.0]), (MotionMode::Active, [0.0; 3]));
        assert_eq!(f([0.0, 0.01, 0.0]), (MotionMode::Active, [0.0; 3]));
    }
    let g = |w, m| infer_motion(m == 1, m == 2, w, [0.0; 3], 0.05);
    assert_eq!(g([f32::NAN, 0.0, 0.0], 0).0, MotionMode::Active);
    assert_eq!(g([1.0, 0.0, 0.0], 1), (MotionMode::Seated, [0.0; 3]));
    assert_eq!(g([0.5, 0.0, 0.0], 2).0, MotionMode::FreeFloat);
}

fn check_mode(on_ring: bool) -> Result<()> {
    for dt_ms in [50_u64, 100, 200] {
        let scaled = 0.049_f32.max(0.98 * (dt_ms as f32 * 0.001));
        for dir in DIRS {
            check_ramp_capped(on_ring, dt_ms, dir, scaled)?;
        }
    }
    Ok(())
}

#[test]
fn attached_ring_sustained_movement_never_exceeds_speed_budget() -> Result<()> {
    check_mode(true)?;
    // 复现 #2642 固定 0.049 格/步在 100ms 间隔下的长程加速。
    check_ramp_capped(true, 100, [1.0, 0.0], 0.049)
}

#[test]
fn overworld_point_report_never_exceeds_speed_budget() -> Result<()> {
    check_mode(false)
}

#[test]
fn legitimate_passive_drift_consumes_zero_active_budget() -> Result<()> {
    let rig = wide_rig(true)?;
    for dt_ms in [50_u64, 100, 200] {
        let dt = dt_ms as f32 * 0.001;
        for (on_ring, init_vel, start) in [
            (false, [30.0_f32, 0.0, 0.0], [0.5, 1.0, 0.5]),
            (true, [28.0_f32, 0.0, 0.0], rig.start),
        ] {
            let sample = sample_frame(&rig.st, on_ring.then_some(rig.space), 0);
            let (mut budget, mut vel, mut mode) = (Budget::new(0), init_vel, MotionMode::Passive);
            let (mut ms, mut pos) = (0_u64, start);
            for _ in 0..5 {
                ms += dt_ms;
                let passive = passive_drift(&sample, pos, vel, mode, dt);
                let speed = passive[0].hypot(passive[2]) / dt;
                assert!(speed > init_vel[0] - 1.0, "ring={on_ring} dt={dt_ms}ms");
                budget = consume_with_passive(&budget, ms, passive, passive, false)
                    .expect("pure passive drift consumes zero active budget");
                (mode, vel) = infer_motion(false, false, passive, passive, dt);
                assert_eq!(mode, MotionMode::Passive, "ring={on_ring} dt={dt_ms}ms");
                if !on_ring {
                    assert!((vel[0] - init_vel[0]).abs() < 1e-2);
                }
                pos = [pos[0] + passive[0], pos[1], pos[2] + passive[2]];
            }
            assert!(consume_with_passive(&budget, ms, [7.0, 0.0, 0.0], [0.0; 3], false).is_some());
        }
    }
    Ok(())
}
