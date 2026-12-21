//! 渲染比例与超分。界面始终按原生分辨率绘制，这里只管场景。

use super::Field;
use serde::{Deserialize, Serialize};

/// 渲染比例的范围和步长，百分比。
const SCALE: (u32, u32, u32) = (35, 100, 5);

/// 场景的绘制分辨率和放大方式。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpscaleSettings {
    /// 每条边占窗口的百分比，100 为原生分辨率。
    pub scale: u32,
    /// 用时域超分补细节；比例为 100 时只起抗锯齿作用。
    pub temporal: bool,
    /// 超分的锐化强度，0 到 1。
    pub sharpness: f32,
}

impl Default for UpscaleSettings {
    fn default() -> Self {
        Self {
            scale: 100,
            temporal: false,
            sharpness: 0.3,
        }
    }
}

impl UpscaleSettings {
    pub(super) fn clamped(mut self) -> Self {
        self.scale = self.scale.clamp(SCALE.0, SCALE.1);
        self.sharpness = if self.sharpness.is_finite() {
            self.sharpness.clamp(0.0, 1.0)
        } else {
            Self::default().sharpness
        };
        self
    }

    /// 滑块位置；不归这里管的字段返回 `None`。
    pub(super) fn fraction(&self, f: Field) -> Option<f32> {
        match f {
            Field::RenderScale => Some((self.scale - SCALE.0) as f32 / (SCALE.1 - SCALE.0) as f32),
            Field::Upscale => Some(f32::from(self.temporal)),
            Field::Sharpness => Some(self.sharpness),
            _ => None,
        }
    }

    /// 按滑块位置写入，返回字段是否归这里管。
    pub(super) fn set_fraction(&mut self, f: Field, t: f32) -> bool {
        match f {
            Field::RenderScale => {
                let steps = (SCALE.1 - SCALE.0) / SCALE.2;
                self.scale = SCALE.0 + (t * steps as f32).round() as u32 * SCALE.2;
            }
            Field::Sharpness => self.sharpness = (t * 20.0).round() / 20.0,
            Field::Upscale => {}
            _ => return false,
        }
        true
    }

    pub(super) fn value_text(&self, f: Field) -> Option<String> {
        match f {
            Field::RenderScale => Some(format!("{}%", self.scale)),
            Field::Upscale => Some(crate::i18n::tr(if self.temporal {
                "settings.val.on"
            } else {
                "settings.val.off"
            })),
            Field::Sharpness => Some(format!("{}%", (self.sharpness * 100.0).round())),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Settings;
    use super::*;

    #[test]
    fn sliders_round_trip_and_files_are_clamped() {
        let mut s = Settings::default();
        for scale in (SCALE.0..=SCALE.1).step_by(SCALE.2 as usize) {
            s.upscale.scale = scale;
            let t = s.fraction(Field::RenderScale);
            s.upscale.scale = 50;
            s.set_fraction(Field::RenderScale, t);
            assert_eq!(s.upscale.scale, scale);
        }
        let s = Settings::from_json(r#"{"upscale": {"scale": 7, "sharpness": 9}}"#).unwrap();
        assert_eq!((s.upscale.scale, s.upscale.sharpness), (35, 1.0));
        assert!(!s.upscale.temporal);
    }

    #[test]
    fn upscaling_is_a_switch() {
        let mut s = Settings::default();
        assert!(Settings::is_toggle(Field::Upscale));
        s.toggle(Field::Upscale);
        assert!(s.upscale.temporal);
        assert_eq!(s.fraction(Field::Upscale), 1.0);
    }
}
