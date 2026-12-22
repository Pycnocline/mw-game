//! 物理共享数据契约：材质、参考系样本、受力请求、接触结果与错误类型。
//!
//! 遵循决策 0011 第六节定义，只包含项目自有类型，不暴露任何外部求解器句柄。
use std::fmt;

/// 稳定材质标识，格式 `"namespace:name"`（如 `"base:stone"`、`"base:ice"`）。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MaterialId(pub String);

impl MaterialId {
    /// 校验并返回材质标识。要求非空且不含首尾空白。
    ///
    /// # Errors
    ///
    /// 标识为空或含首尾空白时返回 [`PhysicsError::InvalidValue`]。
    pub fn new(id: impl Into<String>) -> Result<Self, PhysicsError> {
        let id = id.into();
        if id.is_empty() || id.trim() != id {
            return Err(PhysicsError::InvalidValue(
                "材质标识不能为空或包含首尾空白".into(),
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

impl fmt::Display for MaterialId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// 单种物理材质声明（所有参数均须有限且非负，恢复系数在 `[0.0, 1.0]` 内）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaterialDef {
    /// 静摩擦系数 μs ≥ 0。
    pub static_friction: f32,
    /// 动摩擦系数 μk ≥ 0（通常 ≤ μs）。
    pub kinetic_friction: f32,
    /// 弹性恢复系数 e ∈ [0.0, 1.0]。
    pub restitution: f32,
}

impl MaterialDef {
    /// 校验材质参数是否有限且位于合法区间。
    ///
    /// # Errors
    ///
    /// 存在 NaN、无穷大、负摩擦系数或恢复系数超出 `[0.0, 1.0]` 时返回
    /// [`PhysicsError::InvalidValue`]。
    pub fn validate(&self) -> Result<(), PhysicsError> {
        if !self.static_friction.is_finite() || self.static_friction < 0.0 {
            return Err(PhysicsError::InvalidValue(
                "静摩擦系数必须为有限非负数".into(),
            ));
        }
        if !self.kinetic_friction.is_finite() || self.kinetic_friction < 0.0 {
            return Err(PhysicsError::InvalidValue(
                "动摩擦系数必须为有限非负数".into(),
            ));
        }
        if !self.restitution.is_finite() || !(0.0..=1.0).contains(&self.restitution) {
            return Err(PhysicsError::InvalidValue(
                "弹性恢复系数必须为 [0, 1] 内的有限数".into(),
            ));
        }
        Ok(())
    }
}

/// 将无序材质对规范化为 `(a, b)`，满足 `a <= b`。
#[must_use]
pub fn canonical_pair(a: MaterialId, b: MaterialId) -> (MaterialId, MaterialId) {
    if a <= b {
        (a, b)
    } else {
        (b, a)
    }
}

/// 可选的材质配对覆盖表条目（无序对 `(a, b)` 规范化为 `a <= b`）。
#[derive(Clone, Debug, PartialEq)]
pub struct MaterialPairOverride {
    /// 材质 A 与 B（冻结前规范化排序）。
    pub pair: (MaterialId, MaterialId),
    /// 覆盖后的有效静、动摩擦与恢复系数。
    pub effective: MaterialDef,
    /// 声明来源包 ID，用于冲突仲裁与冻结日志。
    pub source_pack: String,
}

impl MaterialPairOverride {
    /// 规范化材质对顺序并校验覆盖参数。
    ///
    /// # Errors
    ///
    /// 覆盖参数无效时返回 [`PhysicsError::InvalidValue`]。
    pub fn normalized(mut self) -> Result<Self, PhysicsError> {
        self.effective.validate()?;
        self.pair = canonical_pair(self.pair.0, self.pair.1);
        Ok(self)
    }
}

/// 按 `(维度, 位置, 游戏时刻)` 采样的重力与参考系状态。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameSample {
    /// 采样游戏时刻（整数毫秒）。
    pub time_ms: u64,
    /// 所在参考系原点在惯性系中的位置（格）。
    pub origin: [f64; 3],
    /// 局部重力加速度（已转到随体正交轴，格/秒²）。
    pub gravity_local: [f64; 3],
    /// 参考系原点加速度 `a₀`（随体正交轴，格/秒²）。
    pub origin_accel_local: [f64; 3],
    /// 参考系角速度 `ω`（随体正交轴，rad/s）。
    pub spin_local: [f64; 3],
    /// 参考系角加速度 `α`（随体正交轴，rad/s²）。
    pub spin_accel_local: [f64; 3],
}

impl FrameSample {
    /// 构造静止参考系样本（`a₀ = ω = α = 0`）。
    #[must_use]
    pub const fn stationary(time_ms: u64, gravity_local: [f64; 3]) -> Self {
        Self {
            time_ms,
            origin: [0.0; 3],
            gravity_local,
            origin_accel_local: [0.0; 3],
            spin_local: [0.0; 3],
            spin_accel_local: [0.0; 3],
        }
    }

    /// 是否处于静止惯性参考系（原点加速度、角速度与角加速度均为零）。
    #[must_use]
    pub fn is_stationary(&self) -> bool {
        self.origin_accel_local == [0.0; 3]
            && self.spin_local == [0.0; 3]
            && self.spin_accel_local == [0.0; 3]
    }

    /// 校验所有向量分量均为有限值。
    ///
    /// # Errors
    ///
    /// 任一分量包含 NaN 或无穷大时返回 [`PhysicsError::InvalidValue`]。
    pub fn validate(&self) -> Result<(), PhysicsError> {
        let all_finite = |v: [f64; 3]| v.iter().all(|c| c.is_finite());
        if !(all_finite(self.origin)
            && all_finite(self.gravity_local)
            && all_finite(self.origin_accel_local)
            && all_finite(self.spin_local)
            && all_finite(self.spin_accel_local))
        {
            return Err(PhysicsError::InvalidValue(
                "参考系样本包含非有限数值".into(),
            ));
        }
        Ok(())
    }
}

/// 模组提交的受力请求（单位：格、秒、项目质量单位）。
#[derive(Clone, Debug, PartialEq)]
pub enum ForceRequest {
    /// 一次性冲量：通过 `(caller_pack, op_seq)` 保证幂等，重发不再叠加。
    Impulse {
        /// 目标物体标识。
        target_id: u64,
        /// 调用方包标识。
        caller_pack: String,
        /// 幂等操作序号。
        op_seq: u64,
        /// 作用点（随体坐标，格）；`None` 表示质心。
        at_local: Option<[f32; 3]>,
        /// 冲量向量（质量 × 格/秒）。
        impulse_local: [f32; 3],
    },
    /// 持续力：仅在 `[start_ms, expires_at_ms)` 有效，到期自动失效。
    Force {
        /// 目标物体标识。
        target_id: u64,
        /// 调用方包标识。
        caller_pack: String,
        /// 幂等操作序号。
        op_seq: u64,
        /// 生效起始游戏时刻（毫秒）。
        start_ms: u64,
        /// 到期失效游戏时刻（毫秒，不含）。
        expires_at_ms: u64,
        /// 作用点（随体坐标，格）；`None` 表示质心。
        at_local: Option<[f32; 3]>,
        /// 力向量（质量 × 格/秒²）。
        force_local: [f32; 3],
    },
}

/// 接触状态枚举。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContactState {
    /// 无接触或已分离。
    None,
    /// 受压且静摩擦锁住（相对无滑移）。
    Static,
    /// 受压且正在滑动（受动摩擦限制）。
    Sliding,
}

/// 只读接触结果快照。
#[derive(Clone, Debug, PartialEq)]
pub struct ContactResult {
    /// 接触状态。
    pub state: ContactState,
    /// 指向物体受力侧的单位法线（随体轴）。
    pub normal_local: [f32; 3],
    /// 法向支持载荷（质量 × 格/秒²，≥ 0）。
    pub normal_load: f32,
    /// 接触点相对切向速度（格/秒）。
    pub rel_tangent_vel: [f32; 3],
    /// 本步实际施加的切向摩擦冲量（质量 × 格/秒）。
    pub friction_impulse: [f32; 3],
    /// 命中的有效材质 A。
    pub material_a: MaterialId,
    /// 命中的有效材质 B。
    pub material_b: MaterialId,
}

/// 物理注册与请求错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PhysicsError {
    /// 重复的材质键。
    DuplicateMaterial(String),
    /// 引用了未登记的材质或对象。
    UnknownReference(String),
    /// 非有限数或超出有效范围（如负摩擦、负质量、`restitution > 1`）。
    InvalidValue(String),
    /// 两个无显式依赖关系的模组重复覆盖同一材质配对。
    ConflictingPairOverride {
        /// 材质 A 标识。
        a: String,
        /// 材质 B 标识。
        b: String,
        /// 首个声明覆盖的包标识。
        first: String,
        /// 冲突声明覆盖的包标识。
        second: String,
    },
    /// 调用方无权限向目标对象施力或对象已失效。
    PermissionDeniedOrStale(u64),
}

impl fmt::Display for PhysicsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateMaterial(id) => write!(f, "重复的材质标识：{id}"),
            Self::UnknownReference(id) => write!(f, "未登记的材质或对象引用：{id}"),
            Self::InvalidValue(msg) => write!(f, "无效的物理参数：{msg}"),
            Self::ConflictingPairOverride {
                a,
                b,
                first,
                second,
            } => write!(
                f,
                "材质配对 ({a}, {b}) 存在无依赖覆盖冲突：{first} 与 {second}"
            ),
            Self::PermissionDeniedOrStale(id) => write!(f, "无权限施力或目标对象已失效：{id}"),
        }
    }
}

impl std::error::Error for PhysicsError {}
