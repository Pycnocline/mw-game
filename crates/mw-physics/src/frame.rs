//! 参考系动力学：静止快路径、随体系惯性加速度、惯性系对照与 `Drive`/`Pose` 适配。
//!
//! 随体正交系下无接触加速度为：
//! `a_rel = g - a₀ - α × r - 2ω × v_rel - ω × (ω × r)`
//! 其中所有向量均已转换到同一组随体正交轴。
use crate::math::{add, all_finite, cross, scale, sub};
use crate::types::{FrameSample, PhysicsError};
use mw_motion::{Act, Drive, Pose, Rig, SpaceId, Time};
use std::f64::consts::TAU;

/// 随体系无接触加速度分项拆解（格/秒²）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameAccelBreakdown {
    /// 局部重力加速度 `g`。
    pub gravity: [f64; 3],
    /// 参考系原点平动惯性项 `-a₀`。
    pub origin_inertia: [f64; 3],
    /// 欧拉切向项 `-α × r`。
    pub euler: [f64; 3],
    /// 科里奥利偏转项 `-2ω × v_rel`。
    pub coriolis: [f64; 3],
    /// 离心项 `-ω × (ω × r)`。
    pub centrifugal: [f64; 3],
    /// 各项之和。
    pub total: [f64; 3],
}

/// 通用随体参考系加速度拆解，不走静止快路径。
#[must_use]
pub fn frame_accel_general(
    sample: &FrameSample,
    r_local: [f64; 3],
    v_rel_local: [f64; 3],
) -> FrameAccelBreakdown {
    let g = sample.gravity_local;
    let origin_inertia = scale(sample.origin_accel_local, -1.0);
    let euler = scale(cross(sample.spin_accel_local, r_local), -1.0);
    let coriolis = scale(cross(sample.spin_local, v_rel_local), -2.0);
    let omega_r = cross(sample.spin_local, r_local);
    let centrifugal = scale(cross(sample.spin_local, omega_r), -1.0);
    let total = add(
        add(add(g, origin_inertia), add(euler, coriolis)),
        centrifugal,
    );
    FrameAccelBreakdown {
        gravity: g,
        origin_inertia,
        euler,
        coriolis,
        centrifugal,
        total,
    }
}

/// 计算随体系无接触总加速度；静止参考系走快路径，与通用计算数学等价。
#[must_use]
pub fn frame_accel(sample: &FrameSample, r_local: [f64; 3], v_rel_local: [f64; 3]) -> [f64; 3] {
    if sample.is_stationary() {
        return sample.gravity_local;
    }
    frame_accel_general(sample, r_local, v_rel_local).total
}

/// 在随体正交系内以半隐式欧拉推进一个固定物理步（`dt` 秒）。
pub fn integrate_step_local(
    sample: &FrameSample,
    r_local: &mut [f64; 3],
    v_rel_local: &mut [f64; 3],
    dt: f64,
) {
    let a = frame_accel(sample, *r_local, *v_rel_local);
    *v_rel_local = add(*v_rel_local, scale(a, dt));
    *r_local = add(*r_local, scale(*v_rel_local, dt));
}

/// 惯性系质点状态，用于与随体系结果交叉核对。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InertialState {
    /// 惯性系位置（格）。
    pub pos: [f64; 3],
    /// 惯性系速度（格/秒）。
    pub vel: [f64; 3],
}

/// 在外层惯性系内以半隐式欧拉推进一个固定物理步（`dt` 秒）。
pub fn integrate_step_inertial(state: &mut InertialState, gravity_outer: [f64; 3], dt: f64) {
    state.vel = add(state.vel, scale(gravity_outer, dt));
    state.pos = add(state.pos, scale(state.vel, dt));
}

/// 由外层姿态和外层加速度构造随体正交系 [`FrameSample`]。
#[must_use]
pub fn frame_sample_from_pose(
    time_ms: u64,
    pose: &Pose,
    gravity_outer: [f64; 3],
    origin_accel_outer: [f64; 3],
    spin_accel_outer: [f64; 3],
) -> FrameSample {
    FrameSample {
        time_ms,
        origin: pose.at,
        gravity_local: pose.way_in(gravity_outer),
        origin_accel_local: pose.way_in(origin_accel_outer),
        spin_local: pose.way_in(pose.spin),
        spin_accel_local: pose.way_in(spin_accel_outer),
    }
}

/// 计算 [`Drive`] 在 `now` 时刻的解析 `(位置, 速度, 加速度)`，严禁从插值帧差分。
///
/// 对于旋转驱动，位置单位为圈、速度为圈/秒、加速度为圈/秒²；
/// 对于平移驱动，分别为格、格/秒、格/秒²。
#[must_use]
pub fn drive_deriv(drive: &Drive, now: Time) -> (f64, f64, f64) {
    let s = drive.state();
    let over = f64::from(s.over_ms);
    let t = now.since(s.start_ms);
    if t <= 0.0 || t >= over {
        let (pos, rate) = drive.at(now);
        return (pos, rate, 0.0);
    }
    let (pos, rate) = drive.at(now);
    let x = t / over;
    let secs = over / 1000.0;
    let gain = s.target - s.rate;
    let natural_one = secs * (s.rate + gain * 0.5);
    let extra = s.to - s.from - natural_one;
    let d_gain = 6.0 * gain * x * (1.0 - x) / secs;
    let d_extra = 60.0 * extra * x * (1.0 - x) * (1.0 - 2.0 * x) / (secs * secs);
    (pos, rate, d_gain + d_extra)
}

/// 将 `Drive` 的圈/秒与圈/秒²显式乘以 `2π` 转换为 `rad/s` 与 `rad/s²`。
#[must_use]
pub fn drive_spin_vectors(drive: &Drive, axis_unit: [f64; 3], now: Time) -> ([f64; 3], [f64; 3]) {
    let (_turns, rev_s, rev_s2) = drive_deriv(drive, now);
    (
        scale(axis_unit, rev_s * TAU),
        scale(axis_unit, rev_s2 * TAU),
    )
}

/// 从 [`Rig`] 的单个空间驱动构造参考系样本。
///
/// # Errors
///
/// 找不到空间或传入的外层重力向量包含非有限值时返回 [`PhysicsError`]。
pub fn frame_sample_from_rig(
    rig: &Rig,
    id: SpaceId,
    act: Act,
    now: Time,
    gravity_outer: [f64; 3],
) -> Result<FrameSample, PhysicsError> {
    if !all_finite(gravity_outer) {
        return Err(PhysicsError::InvalidValue("重力向量包含非有限数值".into()));
    }
    let pose = rig
        .pose(id, now)
        .ok_or_else(|| PhysicsError::UnknownReference(format!("space:{}", id.index())))?;
    let drive = rig
        .drive(id)
        .ok_or_else(|| PhysicsError::UnknownReference(format!("space:{}", id.index())))?;
    let (_place, rate, accel) = drive_deriv(&drive, now);
    let (origin_accel_outer, spin_accel_outer) = match act {
        Act::Spin(axis) => {
            let world_axis = pose.way_out(axis);
            ([0.0; 3], scale(world_axis, accel * TAU))
        }
        Act::Slide(way) => (scale(way, accel), [0.0; 3]),
    };
    let _ = rate;
    let time_ms = now.ms.max(0) as u64;
    Ok(frame_sample_from_pose(
        time_ms,
        &pose,
        gravity_outer,
        origin_accel_outer,
        spin_accel_outer,
    ))
}

/// 由两个相邻有效物理步姿态估算参考系样本（供无解析 `Drive` 的载具使用）。
///
/// 严禁传入渲染插值帧；要求 `curr_time_ms > prev_time_ms`。
///
/// # Errors
///
/// 时间未严格递增或结果含非有限值时返回 [`PhysicsError::InvalidValue`]。
pub fn sample_from_adjacent_poses(
    prev: &Pose,
    prev_time_ms: u64,
    curr: &Pose,
    curr_time_ms: u64,
    gravity_outer: [f64; 3],
) -> Result<FrameSample, PhysicsError> {
    if curr_time_ms <= prev_time_ms {
        return Err(PhysicsError::InvalidValue(
            "相邻物理步时刻必须严格递增".into(),
        ));
    }
    let dt = (curr_time_ms - prev_time_ms) as f64 / 1000.0;
    let origin_accel_outer = scale(sub(curr.velocity, prev.velocity), 1.0 / dt);
    let spin_accel_outer = scale(sub(curr.spin, prev.spin), 1.0 / dt);
    let sample = frame_sample_from_pose(
        curr_time_ms,
        curr,
        gravity_outer,
        origin_accel_outer,
        spin_accel_outer,
    );
    sample.validate()?;
    Ok(sample)
}

/// 参考系采样锚点：保证首次采样、传送、冻结与解冻时绝不制造虚假冲量。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameAnchor {
    last: Option<(u64, Pose)>,
}

impl FrameAnchor {
    /// 创建空锚点（下一次采样视为首次采样，加速度归零）。
    #[must_use]
    pub const fn new() -> Self {
        Self { last: None }
    }

    /// 传送、冻结或解冻时清空锚点，使下次采样不与旧状态差分。
    pub fn reset(&mut self) {
        self.last = None;
    }

    /// 当前是否持有上一有效物理步样本。
    #[must_use]
    pub const fn has_previous(&self) -> bool {
        self.last.is_some()
    }

    /// 记录当前有效物理步姿态并返回对应的 [`FrameSample`]。
    ///
    /// 首次采样或调用 [`Self::reset`] 后的第一次采样，原点加速度与角加速度均为零。
    ///
    /// # Errors
    ///
    /// 时间未递增或数值非法时返回 [`PhysicsError::InvalidValue`]。
    pub fn sample(
        &mut self,
        time_ms: u64,
        pose: Pose,
        gravity_outer: [f64; 3],
    ) -> Result<FrameSample, PhysicsError> {
        let sample = match self.last {
            Some((prev_ms, prev_pose)) if time_ms > prev_ms => {
                sample_from_adjacent_poses(&prev_pose, prev_ms, &pose, time_ms, gravity_outer)?
            }
            Some((prev_ms, _)) if time_ms < prev_ms => {
                return Err(PhysicsError::InvalidValue("物理步时刻不能倒退".into()));
            }
            _ => {
                let s = frame_sample_from_pose(time_ms, &pose, gravity_outer, [0.0; 3], [0.0; 3]);
                s.validate()?;
                s
            }
        };
        self.last = Some((time_ms, pose));
        Ok(sample)
    }
}
