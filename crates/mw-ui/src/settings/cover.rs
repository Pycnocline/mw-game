//! 装饰草的档位。存盘用名字；认不出的名字按标准档。

use super::{Settings, ShaderTier};
use serde::{Deserialize, Serialize};

/// 地面上只画不存的装饰草画多密、多远。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", from = "String")]
pub enum GroundCover {
    /// 不画。
    Off,
    /// 只有近处，而且稀疏。
    Sparse,
    /// 近处成片，往远处逐圈变稀。
    #[default]
    Standard,
    /// 成片的范围更远。
    Lush,
}

impl GroundCover {
    /// 设置页里从左到右的顺序。
    pub const ALL: [Self; 4] = [Self::Off, Self::Sparse, Self::Standard, Self::Lush];

    /// 界面标签键。
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Off => "settings.val.off",
            Self::Sparse => "settings.val.cover_sparse",
            Self::Standard => "settings.val.cover_standard",
            Self::Lush => "settings.val.cover_lush",
        }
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

impl From<String> for GroundCover {
    fn from(name: String) -> Self {
        match name.as_str() {
            "off" => Self::Off,
            "sparse" => Self::Sparse,
            "lush" => Self::Lush,
            _ => Self::Standard,
        }
    }
}

impl Settings {
    /// 实际画的装饰草档位：低档光影给入门显卡用，最多画到稀疏。
    pub fn shown_cover(&self) -> GroundCover {
        match self.shaders {
            ShaderTier::Low => self.ground_cover.min(GroundCover::Sparse),
            _ => self.ground_cover,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Field;
    use super::*;

    #[test]
    fn every_level_survives_the_slider_and_the_file() {
        for level in GroundCover::ALL {
            let mut s = Settings {
                ground_cover: level,
                ..Settings::default()
            };
            let saved = Settings::from_json(&s.to_json()).unwrap();
            assert_eq!(saved.ground_cover, level);
            let t = s.fraction(Field::GroundCover);
            s.ground_cover = GroundCover::default();
            s.set_fraction(Field::GroundCover, t);
            assert_eq!(s.ground_cover, level);
        }
        let s = Settings::from_json(r#"{"ground_cover": "later"}"#).unwrap();
        assert_eq!(s.ground_cover, GroundCover::Standard);
    }

    #[test]
    fn the_low_shader_tier_thins_the_cover_but_never_adds_any() {
        let shown = |ground_cover| {
            Settings {
                shaders: ShaderTier::Low,
                ground_cover,
                ..Settings::default()
            }
            .shown_cover()
        };
        assert_eq!(shown(GroundCover::Lush), GroundCover::Sparse);
        assert_eq!(shown(GroundCover::Off), GroundCover::Off);
    }
}
