//! 部件的动作：姿态是游戏时间的函数，跳着算、倒着算结果都一样。

use glam::{Mat4, Vec3};
use serde::Deserialize;

/// 坐标轴。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    /// 单位向量。
    pub fn unit(self) -> Vec3 {
        match self {
            Axis::X => Vec3::X,
            Axis::Y => Vec3::Y,
            Axis::Z => Vec3::Z,
        }
    }
}

/// 一段循环曲线：`keys` 是（时刻，值），时刻从 0 到 `period` 递增，首尾应当相接。
#[derive(Clone, Debug, Deserialize)]
pub struct Curve {
    pub period: f32,
    /// 起始相位，秒。
    #[serde(default)]
    pub phase: f32,
    pub keys: Vec<[f32; 2]>,
    /// 两个关键点之间缓入缓出；缺省匀速。
    #[serde(default)]
    pub ease: bool,
}

impl Curve {
    /// `seconds` 时的值。
    pub fn at(&self, seconds: f32) -> f32 {
        let t = (seconds + self.phase).rem_euclid(self.period.max(1e-3));
        let next = self.keys.partition_point(|k| k[0] <= t);
        let (Some(a), b) = (self.keys.get(next.saturating_sub(1)), self.keys.get(next)) else {
            return 0.;
        };
        let Some(b) = b.filter(|b| b[0] > a[0]) else {
            return a[1];
        };
        let f = ((t - a[0]) / (b[0] - a[0])).clamp(0., 1.);
        let f = if self.ease { f * f * (3. - 2. * f) } else { f };
        a[1] + (b[1] - a[1]) * f
    }
}

/// 一个动作。
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    /// 匀速转，`period` 秒一圈，负数反转；`phase` 是起始角度，度。
    Spin {
        axis: Axis,
        pivot: [f32; 3],
        period: f32,
        #[serde(default)]
        phase: f32,
    },
    /// 按曲线摆动，值是度数。
    Swing {
        axis: Axis,
        pivot: [f32; 3],
        curve: Curve,
    },
    /// 按曲线平移，值乘上 `dir`。
    Slide { dir: [f32; 3], curve: Curve },
    /// 按曲线绕 `pivot` 缩放，值是倍数；用于烟团和火星。
    Swell { pivot: [f32; 3], curve: Curve },
}

fn about(pivot: [f32; 3], m: Mat4) -> Mat4 {
    let p = Vec3::from(pivot);
    Mat4::from_translation(p) * m * Mat4::from_translation(-p)
}

impl Op {
    /// `seconds` 时的变换。
    pub fn at(&self, seconds: f32) -> Mat4 {
        match self {
            Op::Spin {
                axis,
                pivot,
                period,
                phase,
            } => {
                let turns = (seconds / period).rem_euclid(1.);
                let angle = turns * std::f32::consts::TAU + phase.to_radians();
                about(*pivot, Mat4::from_axis_angle(axis.unit(), angle))
            }
            Op::Swing { axis, pivot, curve } => {
                let angle = curve.at(seconds).to_radians();
                about(*pivot, Mat4::from_axis_angle(axis.unit(), angle))
            }
            Op::Slide { dir, curve } => {
                Mat4::from_translation(Vec3::from(*dir) * curve.at(seconds))
            }
            Op::Swell { pivot, curve } => {
                about(*pivot, Mat4::from_scale(Vec3::splat(curve.at(seconds))))
            }
        }
    }
}
