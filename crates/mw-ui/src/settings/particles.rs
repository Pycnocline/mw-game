//! 粒子显示档位。存盘用名字；认不出的名字按全部。

use serde::{Deserialize, Serialize};

/// 通用粒子系统的显示密度档位。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", from = "String")]
pub enum ParticleDensity {
    /// 不发射也不绘制粒子。
    Off,
    /// 减少粒子数量，保留关键反馈。
    Reduced,
    /// 全部粒子。
    #[default]
    All,
}

impl ParticleDensity {
    /// 设置页里从左到右的顺序。
    pub const ALL: [Self; 3] = [Self::Off, Self::Reduced, Self::All];

    /// 界面标签键。
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Off => "settings.val.particles_off",
            Self::Reduced => "settings.val.particles_reduced",
            Self::All => "settings.val.particles_all",
        }
    }

    /// 在 [`Self::ALL`] 里的位置，换算成 0 到 1。
    pub(super) fn fraction(self) -> f32 {
        let at = Self::ALL.iter().position(|t| *t == self).unwrap_or(2);
        at as f32 / (Self::ALL.len() - 1) as f32
    }

    pub(super) fn at(fraction: f32) -> Self {
        let last = Self::ALL.len() - 1;
        Self::ALL[((fraction * last as f32).round() as usize).min(last)]
    }
}

impl From<String> for ParticleDensity {
    fn from(name: String) -> Self {
        match name.as_str() {
            "off" => Self::Off,
            "reduced" => Self::Reduced,
            _ => Self::All,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Field, Settings};
    use super::*;

    #[test]
    fn every_level_survives_the_slider_and_the_file() {
        for level in ParticleDensity::ALL {
            let mut s = Settings {
                particles: level,
                ..Settings::default()
            };
            let saved = Settings::from_json(&s.to_json()).unwrap();
            assert_eq!(saved.particles, level);
            let t = s.fraction(Field::Particles);
            s.particles = ParticleDensity::default();
            s.set_fraction(Field::Particles, t);
            assert_eq!(s.particles, level);
        }
        let s = Settings::from_json(r#"{"particles": "unknown"}"#).unwrap();
        assert_eq!(s.particles, ParticleDensity::All);
        assert_eq!(
            Settings::from_json("{}").unwrap().particles,
            ParticleDensity::All
        );
    }
}
