//! 环的尺寸与截面分区。
use std::f64::consts::{PI, TAU};
use std::fmt;

/// 中线半径下限，格。再小时弯曲太明显，脚下的方块会显得歪。
pub const MIN_RADIUS: f64 = 48.0;

/// 地面以下可以挖的层数，再往下是挖不动的骨架。
pub const SKIN_LAYERS: i32 = 3;

/// 平地网格按区块对齐的边长。
const CHUNK: u32 = 16;

/// 尺寸不能用的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeError {
    /// 两个方向的格数须是 16 的正整数倍，绕一圈才能正好接上区块。
    Misaligned,
    /// 中线半径小于 [`MIN_RADIUS`]。
    TooSmall,
    /// 圆角须大于 [`SKIN_LAYERS`]，否则表皮下没有骨架。
    ThinRim,
    /// 圆角占满了截面，甲板不足一个区块宽。
    NoDeck,
}

impl fmt::Display for ShapeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Misaligned => "环面格数没有按区块对齐",
            Self::TooSmall => "环的半径太小",
            Self::ThinRim => "边缘圆角太小，表皮下没有骨架",
            Self::NoDeck => "边缘圆角太大，甲板不够宽",
        })
    }
}

impl std::error::Error for ShapeError {}

/// 截面上的分区。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    /// 朝向圆心的甲板。
    Inner,
    /// 背向圆心的甲板。
    Outer,
    /// 连接两块甲板的圆弧边缘。
    Rim,
}

/// 一座环的尺寸。由整数格数和圆角决定，其余长度都从它们推出。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RingShape {
    along: u32,
    around: u32,
    rim: f64,
    radius: f64,
    deck: f64,
}

/// 截面上一点：法线的径向与轴向分量、圆角中心的轴向位置。
#[derive(Clone, Copy, Debug)]
pub(crate) struct Section {
    pub radial: f64,
    pub axial: f64,
    pub center: f64,
}

impl RingShape {
    /// 标准轨道大环尺寸：沿环 4096 格，绕截面 80 格，圆角 6 格。
    #[must_use]
    pub fn standard() -> Self {
        Self::derive(
            crate::orbital::ORBITAL_ALONG,
            crate::orbital::ORBITAL_AROUND,
            crate::orbital::ORBITAL_RIM,
        )
    }

    /// 按沿环格数、绕截面格数和圆角半径建立尺寸。
    ///
    /// # Errors
    ///
    /// 尺寸不满足 [`ShapeError`] 列出的条件时返回对应原因。
    pub fn new(along: u32, around: u32, rim: f64) -> Result<Self, ShapeError> {
        if along == 0 || around == 0 || along % CHUNK != 0 || around % CHUNK != 0 {
            return Err(ShapeError::Misaligned);
        }
        // 写成“不大于”的反面，让非数也落进错误分支。
        if !(rim.is_finite() && rim > f64::from(SKIN_LAYERS)) {
            return Err(ShapeError::ThinRim);
        }
        let shape = Self::derive(along, around, rim);
        if shape.radius < MIN_RADIUS {
            return Err(ShapeError::TooSmall);
        }
        if shape.deck < f64::from(CHUNK) {
            return Err(ShapeError::NoDeck);
        }
        Ok(shape)
    }

    pub(crate) fn derive(along: u32, around: u32, rim: f64) -> Self {
        Self {
            along,
            around,
            rim,
            radius: f64::from(along) / TAU,
            deck: (f64::from(around) - TAU * rim) / 2.0,
        }
    }

    /// 沿环一圈的格数。
    #[must_use]
    pub fn along(&self) -> u32 {
        self.along
    }

    /// 绕截面一圈的格数。
    #[must_use]
    pub fn around(&self) -> u32 {
        self.around
    }

    /// 圆角半径，也是环厚的一半。
    #[must_use]
    pub fn rim(&self) -> f64 {
        self.rim
    }

    /// 截面中线到圆心的距离。
    #[must_use]
    pub fn radius(&self) -> f64 {
        self.radius
    }

    /// 单块甲板的宽度，不含圆角。
    #[must_use]
    pub fn deck_width(&self) -> f64 {
        self.deck
    }

    /// 外甲板的起点，恰好是绕截面一圈的一半。
    pub(crate) fn outer_start(&self) -> f64 {
        f64::from(self.around) / 2.0
    }

    /// `s` 所在的分区。`s` 可以超出一圈。
    #[must_use]
    pub fn zone(&self, s: f64) -> Zone {
        let s = wrap(s, f64::from(self.around));
        let half = self.outer_start();
        if s < self.deck {
            Zone::Inner
        } else if s >= half && s < half + self.deck {
            Zone::Outer
        } else {
            Zone::Rim
        }
    }

    pub(crate) fn section(&self, s: f64) -> Section {
        let s = wrap(s, f64::from(self.around));
        let half = self.outer_start();
        // 两半的形状关于截面中心对称，后一半把前一半整个反号。
        let (sign, t) = if s < half { (1.0, s) } else { (-1.0, s - half) };
        let edge = self.deck / 2.0;
        let (radial, axial, center) = if t < self.deck {
            (-1.0, 0.0, t - edge)
        } else {
            let a = ((t - self.deck) / self.rim).min(PI);
            (-a.cos(), a.sin(), edge)
        };
        Section {
            radial: sign * radial,
            axial: sign * axial,
            center: sign * center,
        }
    }
}

/// 归到 `[0, n)`。极小的负数加 `n` 会舍入成 `n`，要再归一次。
pub(crate) fn wrap(a: f64, n: f64) -> f64 {
    let r = a.rem_euclid(n);
    if r >= n {
        0.0
    } else {
        r
    }
}
