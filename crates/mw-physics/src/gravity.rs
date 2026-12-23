//! 多星球重力场：同地点各对象共享唯一重力来源，自由落体加速度与质量无关。
//!
//! 重力模型：
//! `g(dim, pos, t) = scale(dim, pos, t) * g_0 * direction_hat(dim, pos, t)`
//! 其中暂定基准 `g_0 = 20.0` 格/秒²（决策 0011）。
use crate::math::{all_finite, len, scale, unit};
use crate::types::PhysicsError;
use mw_motion::Pose;
use std::collections::BTreeMap;

/// 暂定基准重力加速度 `g_0`（格/秒²）。
pub const DEFAULT_BASE_GRAVITY: f64 = 20.0;

/// 普通平面世界的单位重力方向。
pub const DEFAULT_DIRECTION: [f64; 3] = [0.0, -1.0, 0.0];

/// 维度/天体标识（如 `"base:overworld"`）。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DimensionId(pub String);

impl DimensionId {
    /// 校验并返回维度标识。
    ///
    /// # Errors
    ///
    /// 标识为空或含首尾空白时返回 [`PhysicsError::InvalidValue`]。
    pub fn new(id: impl Into<String>) -> Result<Self, PhysicsError> {
        let id = id.into();
        if id.is_empty() || id.trim() != id {
            return Err(PhysicsError::InvalidValue(
                "维度标识不能为空或包含首尾空白".into(),
            ));
        }
        Ok(Self(id))
    }

    /// 返回标识字符串切片。
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// 在特定 `(维度, 位置, 游戏时刻)` 采样得到的重力结果。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GravitySample {
    /// 采样游戏时刻（整数毫秒）。
    pub time_ms: u64,
    /// 采样点在惯性系中的位置（格）。
    pub position: [f64; 3],
    /// 相对基准 `g_0` 的无量纲重力倍率 `s(dim, pos, t)`。
    pub scale: f64,
    /// 基准重力加速度 `g_0`（格/秒²）。
    pub base_gravity: f64,
    /// 单位重力方向向量 `d̂`。
    pub direction: [f64; 3],
    /// 惯性系重力加速度向量（格/秒²），等于 `scale * base_gravity * direction`。
    pub accel: [f64; 3],
}

impl GravitySample {
    /// 将重力加速度向量转换到指定参考系姿态的随体正交轴。
    #[must_use]
    pub fn accel_in_frame(&self, pose: &Pose) -> [f64; 3] {
        pose.way_in(self.accel)
    }
}

/// 多星球局部重力场查询接口。
pub trait GravityField {
    /// 查询 `(dim, pos, time_ms)` 处的重力样本。
    fn sample(&self, dim: &str, pos: [f64; 3], time_ms: u64) -> GravitySample;
}

/// 均匀恒定重力场（适用于普通世界、空间站零重力或显式测试注入）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UniformGravity {
    /// 基准重力加速度 `g_0`（格/秒²）。
    pub base_gravity: f64,
    /// 相对基准的无量纲倍率 `s`。
    pub scale: f64,
    /// 单位重力方向 `d̂`。
    pub direction: [f64; 3],
}

impl UniformGravity {
    /// 普通世界默认重力（`s = 1.0`, `g_0 = 20.0`, `d̂ = (0, -1, 0)`）。
    #[must_use]
    pub const fn overworld() -> Self {
        Self {
            base_gravity: DEFAULT_BASE_GRAVITY,
            scale: 1.0,
            direction: DEFAULT_DIRECTION,
        }
    }

    /// 返回均匀重力加速度的大小（格/秒²）。
    #[must_use]
    pub const fn magnitude(&self) -> f64 {
        self.scale * self.base_gravity
    }

    /// 零重力环境（`s = 0.0`），用于深空或纯旋转空间站。
    #[must_use]
    pub const fn zero() -> Self {
        Self {
            base_gravity: DEFAULT_BASE_GRAVITY,
            scale: 0.0,
            direction: DEFAULT_DIRECTION,
        }
    }

    /// 按显式参数构建均匀重力场并校验合法性。
    ///
    /// # Errors
    ///
    /// `base_gravity` 或 `scale` 为负/非有限值，或 `direction` 无法归一化时返回
    /// [`PhysicsError::InvalidValue`]。
    pub fn new(base_gravity: f64, scale: f64, direction: [f64; 3]) -> Result<Self, PhysicsError> {
        if !base_gravity.is_finite() || base_gravity < 0.0 {
            return Err(PhysicsError::InvalidValue(
                "基准重力加速度必须为有限非负数".into(),
            ));
        }
        if !scale.is_finite() || scale < 0.0 {
            return Err(PhysicsError::InvalidValue(
                "重力倍率必须为有限非负数".into(),
            ));
        }
        let direction = unit(direction)
            .ok_or_else(|| PhysicsError::InvalidValue("重力方向必须为非零有限向量".into()))?;
        Ok(Self {
            base_gravity,
            scale,
            direction,
        })
    }

    /// 直接按目标加速度向量构建均匀重力场（常用于测试注入，如 `[0.0, -10.0, 0.0]`）。
    ///
    /// # Errors
    ///
    /// 加速度包含非有限值时返回 [`PhysicsError::InvalidValue`]。
    pub fn with_accel(accel: [f64; 3]) -> Result<Self, PhysicsError> {
        if !all_finite(accel) {
            return Err(PhysicsError::InvalidValue(
                "注入的重力加速度包含非有限数值".into(),
            ));
        }
        let mag = len(accel);
        if mag <= 1e-12 {
            return Ok(Self::zero());
        }
        Ok(Self {
            base_gravity: DEFAULT_BASE_GRAVITY,
            scale: mag / DEFAULT_BASE_GRAVITY,
            direction: scale(accel, 1.0 / mag),
        })
    }
}

impl GravityField for UniformGravity {
    fn sample(&self, _dim: &str, pos: [f64; 3], time_ms: u64) -> GravitySample {
        GravitySample {
            time_ms,
            position: pos,
            scale: self.scale,
            base_gravity: self.base_gravity,
            direction: self.direction,
            accel: scale(self.direction, self.scale * self.base_gravity),
        }
    }
}

/// 按维度查询的多星球重力表，未登记维度回退至默认重力。
#[derive(Clone, Debug, PartialEq)]
pub struct GravityTable {
    default_field: UniformGravity,
    by_dim: BTreeMap<String, UniformGravity>,
}

impl GravityTable {
    /// 创建带默认重力场的空重力表。
    #[must_use]
    pub fn new(default_field: UniformGravity) -> Self {
        Self {
            default_field,
            by_dim: BTreeMap::new(),
        }
    }

    /// 登记或覆盖指定维度的均匀重力场。
    pub fn set_dimension(&mut self, dim: impl Into<String>, field: UniformGravity) {
        self.by_dim.insert(dim.into(), field);
    }

    /// 查询指定维度对应的重力配置。
    #[must_use]
    pub fn get_dimension(&self, dim: &str) -> &UniformGravity {
        self.by_dim.get(dim).unwrap_or(&self.default_field)
    }
}

impl Default for GravityTable {
    fn default() -> Self {
        Self::new(UniformGravity::overworld())
    }
}

impl GravityField for GravityTable {
    fn sample(&self, dim: &str, pos: [f64; 3], time_ms: u64) -> GravitySample {
        self.get_dimension(dim).sample(dim, pos, time_ms)
    }
}

/// 计算给定质量试件在重力样本下的自由落体加速度。
///
/// 校验质量必须为正有限值；返回结果与质量无关，确保同地点各物体自由落体一致。
///
/// # Errors
///
/// `mass` 不是正有限值时返回 [`PhysicsError::InvalidValue`]。
pub fn free_fall_accel(sample: &GravitySample, mass: f64) -> Result<[f64; 3], PhysicsError> {
    if !mass.is_finite() || mass <= 0.0 {
        return Err(PhysicsError::InvalidValue("质量必须为正有限值".into()));
    }
    Ok(sample.accel)
}
