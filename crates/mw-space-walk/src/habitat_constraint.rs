//! 旋转居住舱显式约束、受力来源说明与三态接触快照。
//!
//! 遵循决策 0011：
//! - 区分“在舱内”“脚底接触”“受到压力”三种状态，进入区域绝不自动授予站立。
//! - 外甲板或低转速维修环若需行走，必须通过 [`SurfaceConstraint`] 显式施加法向附着力。
//! - 断电、超限或移除约束的同一物理步，附着力立即归零。
use mw_physics::ContactState;
use mw_ring::Zone;

/// 显式表面附着约束的种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConstraintKind {
    /// 磁力靴：脚底接近表面且通电时提供法向吸力。
    MagBoots,
    /// 安全绳：限长/限载牵引，解除或断电即刻松开。
    Tether,
}

/// 可开关、可移除的显式表面附着约束（如磁力靴或安全绳）。
///
/// 通过同一套 `mw-physics` 接触与摩擦接口结算；不得充当隐藏假重力。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceConstraint {
    /// 约束种类。
    pub kind: ConstraintKind,
    /// 是否通电或有效。置为 `false` 后同一物理步立即解除。
    pub powered: bool,
    /// 沿当地 `-up` 方向施加的法向附着加速度（格/秒²，≥ 0）。
    pub pull_accel: f64,
    /// 约束可承受的最大法向载荷/质量（格/秒²）；`None` 时等于 `pull_accel`。
    pub max_accel: Option<f64>,
    /// 允许吸附的最大离地间隙（格），避免远处的自由物体被吸向甲板。
    pub reach: f64,
}

impl SurfaceConstraint {
    /// 构造通电的磁力靴约束。
    #[must_use]
    pub const fn mag_boots(pull_accel: f64, reach: f64) -> Self {
        Self {
            kind: ConstraintKind::MagBoots,
            powered: true,
            pull_accel,
            max_accel: Some(pull_accel),
            reach,
        }
    }

    /// 构造通电的安全绳约束。
    #[must_use]
    pub const fn tether(pull_accel: f64, max_accel: Option<f64>, reach: f64) -> Self {
        Self {
            kind: ConstraintKind::Tether,
            powered: true,
            pull_accel,
            max_accel,
            reach,
        }
    }

    /// 当前间隙下的有效附着加速度（格/秒²）。未通电、超限或超出作用距离时为 `0.0`。
    #[must_use]
    pub fn effective_pull(&self, gap: f64) -> f64 {
        if !self.powered || !self.pull_accel.is_finite() || self.pull_accel <= 0.0 {
            return 0.0;
        }
        if !gap.is_finite() || gap > self.reach {
            return 0.0;
        }
        self.pull_accel
    }

    /// 检查所需法向拉力是否超过约束上限。
    #[must_use]
    pub fn within_limit(&self, required_pull: f64) -> bool {
        match self.max_accel {
            Some(limit) => limit.is_finite() && required_pull <= limit + 1e-9,
            None => true,
        }
    }
}

/// 居住舱不同区域的受力来源说明（对应 #2079 与决策 0011）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForceSource {
    /// 纯旋转离心载荷与表面法向支持力（内甲板或朝向转轴的圆弧）。
    CentrifugalAndContact,
    /// 显式可移除附着约束（外甲板、低转速维修环或外侧圆弧）。
    ExplicitConstraint,
    /// 无正法向压力，按自由惯性与外力运动。
    Unsupported,
}

/// 按分区、法向载荷与约束状态给出受力来源。
#[must_use]
pub const fn ring_force_source(zone: Zone, normal_load: f64, constrained: bool) -> ForceSource {
    if normal_load <= 0.0 {
        return ForceSource::Unsupported;
    }
    if constrained {
        return ForceSource::ExplicitConstraint;
    }
    match zone {
        Zone::Inner | Zone::Rim => ForceSource::CentrifugalAndContact,
        Zone::Outer => ForceSource::Unsupported,
    }
}

/// 区分“正在舱内”“脚底接触”“受到压力”三种状态的接触快照。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HabitatContact {
    /// 是否处于居住舱体积内（进入区域绝不自动授予站立）。
    pub in_volume: bool,
    /// 脚底是否几何接触支撑面。
    pub feet_touching: bool,
    /// 受压法向支持载荷除以质量（格/秒²，≥ 0）。
    pub normal_load_per_mass: f64,
    /// 接触求解状态。
    pub state: ContactState,
    /// 当前步是否受到显式附着约束作用。
    pub constrained: bool,
    /// 本步切向摩擦冲量（随体直角基底，质量 × 格/秒）。
    pub friction_impulse: [f64; 3],
    /// 受力来源。
    pub force_source: Option<ForceSource>,
}

impl Default for HabitatContact {
    fn default() -> Self {
        Self {
            in_volume: false,
            feet_touching: false,
            normal_load_per_mass: 0.0,
            state: ContactState::None,
            constrained: false,
            friction_impulse: [0.0; 3],
            force_source: None,
        }
    }
}

impl HabitatContact {
    /// 只有脚底几何接触且受到正法向压力时，才算有效支撑/站立。
    #[must_use]
    pub fn is_supported(&self) -> bool {
        self.feet_touching && self.normal_load_per_mass > 0.0
    }
}
