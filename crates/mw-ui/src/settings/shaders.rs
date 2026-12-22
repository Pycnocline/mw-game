//! 光影档位。存盘用名字，以后加档位不影响已有选择；认不出的名字按标准档。

use serde::{Deserialize, Serialize};

/// 光影档位，只列已经做好的。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", from = "String")]
pub enum ShaderTier {
    /// 顶点光照、环境遮蔽和雾。
    #[default]
    Standard,
    /// 晚霞、方块云、近处阴影和水面反天空，给入门显卡和核显。
    Low,
    /// 加上太阳阴影、光柱和水面反射。
    High,
    /// 画质优先，还在测试。没有多重采样，锯齿交给时域抗锯齿。
    Top,
}

impl ShaderTier {
    /// 设置页里从左到右的顺序。
    pub const ALL: [Self; 4] = [Self::Standard, Self::Low, Self::High, Self::Top];

    /// 界面标签键。
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Standard => "settings.val.shaders_standard",
            Self::Low => "settings.val.shaders_low",
            Self::High => "settings.val.shaders_high",
            Self::Top => "settings.val.shaders_top",
        }
    }

    /// 没有多重采样，锯齿要靠时域抗锯齿。
    pub fn needs_smoothing(self) -> bool {
        self == Self::Top
    }

    /// 在 [`Self::ALL`] 里的位置，换算成 0 到 1。
    pub(super) fn fraction(self) -> f32 {
        let at = Self::ALL.iter().position(|t| *t == self).unwrap_or(0);
        at as f32 / (Self::ALL.len() - 1) as f32
    }

    pub(super) fn at(fraction: f32) -> Self {
        let last = Self::ALL.len() - 1;
        Self::ALL[((fraction * last as f32).round() as usize).min(last)]
    }
}

impl From<String> for ShaderTier {
    fn from(name: String) -> Self {
        match name.as_str() {
            "low" => Self::Low,
            "high" => Self::High,
            "top" => Self::Top,
            _ => Self::Standard,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Field, Settings};
    use super::*;

    #[test]
    fn every_tier_survives_the_slider_and_the_file() {
        for tier in ShaderTier::ALL {
            let mut s = Settings {
                shaders: tier,
                ..Settings::default()
            };
            let t = s.fraction(Field::Shaders);
            let saved = Settings::from_json(&s.to_json()).unwrap();
            assert_eq!(saved.shaders, tier);
            let smooth = tier == ShaderTier::Top;
            assert_eq!(saved.upscale.temporal(), smooth, "读档后就要对");
            s.shaders = ShaderTier::default();
            s.set_fraction(Field::Shaders, t);
            assert_eq!(s.shaders, tier);
            assert_eq!(s.upscale.temporal(), smooth);
        }
    }

    #[test]
    fn files_use_names_and_unknown_names_mean_standard() {
        let s = Settings::from_json(r#"{"shaders": "high"}"#).unwrap();
        assert_eq!(s.shaders, ShaderTier::High);
        let s = Settings::from_json(r#"{"shaders": "top"}"#).unwrap();
        assert_eq!(s.shaders, ShaderTier::Top);
        let s = Settings::from_json(r#"{"shaders": "later", "fov": 90}"#).unwrap();
        assert_eq!((s.shaders, s.fov), (ShaderTier::Standard, 90.));
    }
}
