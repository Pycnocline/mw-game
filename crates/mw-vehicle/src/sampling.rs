//! 载具统一重力采样与实际物理步参考系状态。
//!
//! 严禁使用渲染插值姿态差分加速度；传送、冻结或解冻后清空锚点，防止产生虚假冲量。
use crate::craft::CraftId;
use crate::world::World;
use mw_motion::Pose;
use mw_physics::{
    frame_sample_from_pose, FrameSample, GravityField, GravitySample, PhysicsError, UniformGravity,
};

/// 载具格子原点与质心的运动快照，用于区分原点速度和质心速度。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OriginAndCenter {
    /// 格子原点在惯性系中的位置（格）。
    pub origin: [f64; 3],
    /// 格子原点在惯性系中的速度（格/秒）。
    pub origin_vel: [f64; 3],
    /// 格子原点由实际物理步差分得到的加速度（格/秒²）。
    pub origin_accel: [f64; 3],
    /// 质心在惯性系中的位置（格）。
    pub center: [f64; 3],
    /// 质心在惯性系中的速度（格/秒）。
    pub center_vel: [f64; 3],
    /// 角速度（惯性系，rad/s）。
    pub spin: [f64; 3],
    /// 由实际物理步差分得到的角加速度（惯性系，rad/s²）。
    pub spin_accel: [f64; 3],
}

/// 单个载具的实际物理步采样状态（不含渲染插值）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CraftMotion {
    pub prev_pose: Pose,
    pub sample: FrameSample,
    pub origin_accel_outer: [f64; 3],
    pub spin_accel_outer: [f64; 3],
}

impl World {
    /// 注入统一重力场（来自 `mw-physics`），覆盖回退标量 `tune.gravity`。
    pub fn set_gravity_field(&mut self, field: UniformGravity) {
        self.gravity_field = Some(field);
        for c in self.crafts.values() {
            self.bodies[c.body].wake_up(true);
        }
    }

    /// 注入单点采样到的统一重力样本，供跑道、机舱与测试共享同一重力源。
    ///
    /// # Errors
    ///
    /// 重力加速度包含非有限值时返回 [`PhysicsError::InvalidValue`]。
    pub fn set_gravity_sample(&mut self, sample: GravitySample) -> Result<(), PhysicsError> {
        let field = UniformGravity::with_accel(sample.accel)?;
        self.time_ms = sample.time_ms;
        self.set_gravity_field(field);
        Ok(())
    }

    /// 清除显式重力场，回退到 `tune.gravity` 沿 `-Y`。
    pub fn clear_gravity_field(&mut self) {
        self.gravity_field = None;
    }

    /// 设置当前物理步对应的游戏时刻（整数毫秒）。
    pub fn set_time_ms(&mut self, time_ms: u64) {
        self.time_ms = time_ms;
    }

    /// 查询指定世界位置与时刻的统一重力样本。
    #[must_use]
    pub fn gravity_sample(&self, at: [f64; 3], time_ms: u64) -> GravitySample {
        match self.gravity_field {
            Some(field) => field.sample("mw-vehicle", at, time_ms),
            None => UniformGravity::with_accel([0.0, -f64::from(self.tune.gravity.max(0.0)), 0.0])
                .unwrap_or_else(|_| UniformGravity::zero())
                .sample("mw-vehicle", at, time_ms),
        }
    }

    pub(crate) fn effective_tune(&self, at: [f64; 3]) -> crate::tune::Tune {
        let g = self.gravity_sample(at, self.time_ms).accel;
        let mag = (g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt() as f32;
        crate::tune::Tune {
            gravity: mag,
            ..self.tune
        }
    }

    /// 清除指定载具的上一物理步采样锚点（传送、读档、冻结/解冻后调用）。
    pub fn reset_motion_anchor(&mut self, id: CraftId) {
        self.motion.remove(&id);
    }

    /// 读取载具格子原点与质心的运动状态，显式区分原点速度与质心速度。
    #[must_use]
    pub fn origin_and_center(&self, id: CraftId) -> Option<OriginAndCenter> {
        let c = self.crafts.get(&id)?;
        let b = &self.bodies[c.body];
        let pose = self.pose_of(c);
        let (origin_accel, spin_accel) = self.motion.get(&id).map_or(([0.0; 3], [0.0; 3]), |m| {
            (m.origin_accel_outer, m.spin_accel_outer)
        });
        let com = b.center_of_mass();
        let com_v = b.linvel();
        Some(OriginAndCenter {
            origin: pose.at,
            origin_vel: pose.velocity,
            origin_accel,
            center: [f64::from(com.x), f64::from(com.y), f64::from(com.z)],
            center_vel: [f64::from(com_v.x), f64::from(com_v.y), f64::from(com_v.z)],
            spin: pose.spin,
            spin_accel,
        })
    }

    /// 读取载具由实际物理步生成的随体 [`FrameSample`]；从未步进或刚重置时加速度为零。
    #[must_use]
    pub fn frame_sample(&self, id: CraftId) -> Option<FrameSample> {
        if let Some(m) = self.motion.get(&id) {
            return Some(m.sample);
        }
        let c = self.crafts.get(&id)?;
        let pose = self.pose_of(c);
        let g = self.gravity_sample(pose.at, self.time_ms).accel;
        Some(frame_sample_from_pose(
            self.time_ms,
            &pose,
            g,
            [0.0; 3],
            [0.0; 3],
        ))
    }

    pub(crate) fn record_step_motion(&mut self, ids: &[CraftId]) {
        let dt = f64::from(self.dt).max(1e-9);
        for &id in ids {
            let Some(c) = self.crafts.get(&id) else {
                self.motion.remove(&id);
                continue;
            };
            let pose = self.pose_of(c);
            let g = self.gravity_sample(pose.at, self.time_ms).accel;
            let (origin_accel_outer, spin_accel_outer) = match self.motion.get(&id) {
                Some(prev) => {
                    let a = std::array::from_fn(|i| {
                        (pose.velocity[i] - prev.prev_pose.velocity[i]) / dt
                    });
                    let alpha =
                        std::array::from_fn(|i| (pose.spin[i] - prev.prev_pose.spin[i]) / dt);
                    (a, alpha)
                }
                None => ([0.0; 3], [0.0; 3]),
            };
            let sample = frame_sample_from_pose(
                self.time_ms,
                &pose,
                g,
                origin_accel_outer,
                spin_accel_outer,
            );
            self.motion.insert(
                id,
                CraftMotion {
                    prev_pose: pose,
                    sample,
                    origin_accel_outer,
                    spin_accel_outer,
                },
            );
        }
    }
}
