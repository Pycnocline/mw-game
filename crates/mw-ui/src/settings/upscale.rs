//! 渲染比例与超分。界面始终按原生分辨率绘制，这里只管场景。

use super::Field;
use serde::{Deserialize, Serialize};

/// 渲染比例的范围和步长，百分比。
const SCALE: (u32, u32, u32) = (35, 100, 5);
/// 降低渲染比例时是否默认打开超分。macOS 的实现还没有真机验证，先由玩家自己打开。
const AUTO: bool = !cfg!(target_os = "macos");

/// 场景的绘制分辨率和放大方式。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpscaleSettings {
    /// 每条边占窗口的百分比，100 为原生分辨率。
    pub scale: u32,
    /// 玩家是否打开时域超分；没选过时为 `None`，实际取值见 [`Self::temporal`]。
    pub temporal: Option<bool>,
    /// 超分的锐化强度，0 到 1。
    pub sharpness: f32,
}

impl Default for UpscaleSettings {
    fn default() -> Self {
        Self {
            scale: 100,
            temporal: None,
            sharpness: 0.3,
        }
    }
}

impl UpscaleSettings {
    /// 是否用时域超分补细节。玩家没选过时，比例低于 100 就打开；
    /// 比例为 100 时它只起抗锯齿作用，默认关闭。
    pub fn temporal(&self) -> bool {
        self.temporal.unwrap_or(AUTO && self.scale < SCALE.1)
    }

    /// 降低了比例却没开超分，画面会发糊。
    pub(crate) fn blurry(&self) -> bool {
        self.scale < SCALE.1 && !self.temporal()
    }

    pub(super) fn toggle(&mut self) {
        self.temporal = Some(!self.temporal());
    }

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
            Field::Upscale => Some(f32::from(self.temporal())),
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
            Field::Upscale => Some(crate::i18n::tr(if self.temporal() {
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
        assert_eq!(s.upscale.temporal, None);
    }

    #[test]
    fn upscaling_is_a_switch() {
        let mut s = Settings::default();
        assert!(Settings::is_toggle(Field::Upscale));
        s.toggle(Field::Upscale);
        assert_eq!(s.upscale.temporal, Some(true));
        assert_eq!(s.fraction(Field::Upscale), 1.0);
    }

    #[test]
    fn lowering_the_scale_turns_upscaling_on_until_the_player_chooses() {
        let mut s = Settings::default();
        assert!(!s.upscale.temporal());
        s.upscale.scale = 65;
        assert_eq!(s.upscale.temporal(), AUTO);
        assert_eq!(s.upscale.blurry(), !AUTO);
        s.upscale.temporal = Some(true);
        s.toggle(Field::Upscale);
        s.upscale.scale = 50;
        assert!(!s.upscale.temporal() && s.upscale.blurry());
        let back = Settings::from_json(&s.to_json()).unwrap();
        assert_eq!(back.upscale, s.upscale);
    }
}
