//! 轨道大环的默认尺寸、额定角速度/周期推导、内甲板建筑限高与进出空间阈值。
//!
//! 所有公式均从实际内甲板半径 `r0 = N / (2π) - rim` 与给定地表重力 `g_surface` 推导，
//! 禁止在调用侧硬编码旋转周期或限高常量。
use crate::field::{FIELD_ENTER, FIELD_LEAVE};
use crate::grid::Cell;
use crate::shape::{RingShape, Zone};
use std::f64::consts::TAU;

/// 新建标准轨道大环的沿环格数（按 16 格区块对齐；内半径约 645.90 格）。
pub const ORBITAL_ALONG: u32 = 4096;
/// 新建标准轨道大环的绕截面格数。
pub const ORBITAL_AROUND: u32 = 80;
/// 新建标准轨道大环的圆角半径（也是半厚度，格）。
pub const ORBITAL_RIM: f64 = 6.0;

/// 旧版大环与熔星炉外环的沿环格数（保留给既有存档与登环桥几何兼容）。
pub const LEGACY_ALONG: u32 = 480;
/// 旧版大环与熔星炉外环的绕截面格数。
pub const LEGACY_AROUND: u32 = 80;
/// 旧版大环与熔星炉外环的圆角半径（格）。
pub const LEGACY_RIM: f64 = 6.0;

/// 默认最大沿环净距收窄比例 `ε`（5%）。
pub const DEFAULT_NARROW_EPSILON: f64 = 0.05;
/// 默认最高层最低离心加速度与地表重力之比 `a_min / g_surface`（90%）。
pub const DEFAULT_MIN_GRAVITY_RATIO: f64 = 0.90;

/// 内甲板进入阈值相对于 `H_max` 的额外余量（格）。
const ENTER_HEADROOM: f64 = 4.0;
/// 内甲板离开阈值相对于 `H_max` 的额外余量（格）。
const LEAVE_HEADROOM: f64 = 8.0;

/// 在大环某一格尝试放置方块的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceCheck {
    /// 允许放置。
    Allowed,
    /// 落在圆弧边缘或表皮以下的骨架内。
    NotBuildable,
    /// 超出内甲板限高，附带本环整格上限 `max_height`（顶面 `h + 1 <= max_height`）。
    OverHeight {
        /// 本环允许的内甲板最大整格高度 `H_max`。
        max_height: i32,
    },
}

impl RingShape {
    /// 旧版标准尺寸（沿环 480 格，绕截面 80 格，圆角 6 格），用于旧存档与熔星炉外环。
    #[must_use]
    pub fn legacy() -> Self {
        Self::derive(LEGACY_ALONG, LEGACY_AROUND, LEGACY_RIM)
    }

    /// 按空间存档的 `(along, around)` 尺寸构造环形状，沿用标准圆角厚度。
    #[must_use]
    pub fn for_dimensions(along: u32, around: u32) -> Option<Self> {
        Self::new(along, around, ORBITAL_RIM).ok()
    }

    /// 内甲板表面到转轴的距离 `r0 = N / (2π) - rim`（格）。
    #[must_use]
    pub fn inner_deck_radius(&self) -> f64 {
        self.radius() - self.rim()
    }

    /// 按内甲板半径与地表重力计算的额定角速度大小 `|ω| = sqrt(g_surface / r0)`（弧度/秒）。
    ///
    /// 非正或非有限输入返回 `0.0`。
    #[must_use]
    pub fn rated_omega(&self, g_surface: f64) -> f64 {
        let r0 = self.inner_deck_radius();
        if !g_surface.is_finite() || g_surface <= 0.0 || !r0.is_finite() || r0 <= 0.0 {
            return 0.0;
        }
        (g_surface / r0).sqrt()
    }

    /// 按内甲板半径与地表重力计算的额定旋转周期 `T = 2π * sqrt(r0 / g_surface)`（秒）。
    ///
    /// 非正或非有限输入返回 `0.0`。
    #[must_use]
    pub fn rated_period(&self, g_surface: f64) -> f64 {
        let omega = self.rated_omega(g_surface);
        if omega <= 0.0 {
            return 0.0;
        }
        TAU / omega
    }

    /// 额定旋转速率（圈/秒），等于 `1 / T`。非正或非有限输入返回 `0.0`。
    #[must_use]
    pub fn rated_rev_per_sec(&self, g_surface: f64) -> f64 {
        let period = self.rated_period(g_surface);
        if period <= 0.0 {
            return 0.0;
        }
        1.0 / period
    }

    /// 按净距收窄上限 `epsilon` 与最低加速度阈值 `a_min` 计算内甲板整格建筑上限 `H_max`。
    ///
    /// 公式：`H_max = floor(r0 * min(epsilon, 1 - a_min / g_surface))`；
    /// 需满足 `0 < a_min < g_surface` 与 `epsilon > 0`，否则返回 `0`。
    #[must_use]
    pub fn max_build_height(&self, epsilon: f64, a_min: f64, g_surface: f64) -> i32 {
        let valid = epsilon.is_finite()
            && epsilon > 0.0
            && a_min.is_finite()
            && g_surface.is_finite()
            && a_min > 0.0
            && a_min < g_surface;
        if !valid {
            return 0;
        }
        let ratio = epsilon.min(1.0 - a_min / g_surface);
        let r0 = self.inner_deck_radius();
        if !r0.is_finite() || r0 <= 0.0 {
            return 0;
        }
        (r0 * ratio).floor().max(0.0) as i32
    }

    /// 使用默认阈值（收窄上限 5%，最高层至少 90% 地表重力）计算本环内甲板限高 `H_max`。
    #[must_use]
    pub fn inner_build_height_limit(&self) -> i32 {
        self.max_build_height(DEFAULT_NARROW_EPSILON, DEFAULT_MIN_GRAVITY_RATIO, 1.0)
    }

    /// 该格是否位于内甲板且超过本环建筑限高 `H_max`（`h + 1 > H_max`）。
    ///
    /// 按原始内甲板表面 `h = 0` 计算，垫高地基、从侧面搭出或跨接缝都不会重置。
    #[must_use]
    pub fn is_over_height(&self, c: Cell) -> bool {
        let c = self.normalize(c);
        self.zone(f64::from(c.s)) == Zone::Inner && c.h + 1 > self.inner_build_height_limit()
    }

    /// 校验能否在该格放置方块（区分边缘/骨架不可建与内甲板超限）。
    ///
    /// 外甲板、圆弧边缘与表皮层保持原有规则；拆除只检查 [`Self::buildable`]，
    /// 使旧存档中已存在的超高方块仍可拆除。
    #[must_use]
    pub fn check_place(&self, c: Cell) -> PlaceCheck {
        if !self.buildable(c) {
            return PlaceCheck::NotBuildable;
        }
        let c = self.normalize(c);
        if self.zone(f64::from(c.s)) == Zone::Inner {
            let max_height = self.inner_build_height_limit();
            if c.h + 1 > max_height {
                return PlaceCheck::OverHeight { max_height };
            }
        }
        PlaceCheck::Allowed
    }

    /// 能否在该格放置新方块。
    #[must_use]
    pub fn placeable(&self, c: Cell) -> bool {
        self.check_place(c) == PlaceCheck::Allowed
    }

    /// 进入环面重力范围的高度阈值（格），确保登至 `H_max` 途中不会意外脱离。
    #[must_use]
    pub fn field_enter(&self) -> f64 {
        FIELD_ENTER.max(f64::from(self.inner_build_height_limit()) + ENTER_HEADROOM)
    }

    /// 离开环面重力范围的高度阈值（格），高于 [`Self::field_enter`] 防止边界抖动。
    #[must_use]
    pub fn field_leave(&self) -> f64 {
        FIELD_LEAVE.max(f64::from(self.inner_build_height_limit()) + LEAVE_HEADROOM)
    }
}
