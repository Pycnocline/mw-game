//! 渲染比例与超分。界面始终按原生分辨率绘制，这里只管场景。

use super::Field;
use serde::{Deserialize, Serialize};

/// 渲染比例的范围和步长，百分比。
const SCALE: (u8, u8, u8) = (35, 100, 5);
/// 滑块的格数：每档比例一格，最右边再加一格“自动”。
const STEPS: u8 = (SCALE.1 - SCALE.0) / SCALE.2 + 1;
/// 降低渲染比例时是否默认打开超分。macOS 的实现还没有真机验证，先由玩家自己打开。
const AUTO: bool = !cfg!(target_os = "macos");

/// 时域超分用哪种算法。存盘用名字，认不出的名字按通用算法。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", from = "String")]
pub enum UpscaleMethod {
    /// 各家显卡都能用的算法。
    #[default]
    General,
    /// 自研的，按方块世界定制；静止画面更清楚，通用算法用不了的电脑也能用。
    Own,
    /// XeSS-SR，要玩家自己把库文件放到游戏旁边。
    XessSr,
}

impl From<String> for UpscaleMethod {
    fn from(name: String) -> Self {
        match name.as_str() {
            "own" => Self::Own,
            "xess_sr" => Self::XessSr,
            _ => Self::General,
        }
    }
}

/// 场景的绘制分辨率和放大方式。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpscaleSettings {
    /// 玩家选的比例：每条边占窗口的百分比，100 为原生分辨率。`None` 是“自动”，
    /// 实际取值见 [`Self::scale`]。
    pub scale: Option<u8>,
    /// “自动”现在取多少，由客户端按窗口尺寸和光影档位填。
    #[serde(skip, default = "native")]
    pub auto_scale: u8,
    /// 现在的光影没有多重采样，锯齿要靠时域抗锯齿。改光影档位时跟着变，
    /// 启动参数指定了档位时由客户端填。
    #[serde(skip)]
    pub needs_smoothing: bool,
    /// 玩家是否打开时域超分；没选过时为 `None`，实际取值见 [`Self::temporal`]。
    pub temporal: Option<bool>,
    /// 超分的锐化强度，0 到 1。
    pub sharpness: f32,
    /// 玩家选的算法；能不能用见 [`Self::method`]。
    pub method: UpscaleMethod,
    /// 游戏旁边有没有 XeSS-SR 的库文件，由客户端读设置时填。没有就选不到它。
    #[serde(skip)]
    pub xess_installed: bool,
}

fn native() -> u8 {
    SCALE.1
}

impl Default for UpscaleSettings {
    fn default() -> Self {
        Self {
            scale: Some(SCALE.1),
            auto_scale: SCALE.1,
            needs_smoothing: false,
            temporal: None,
            sharpness: 0.3,
            method: UpscaleMethod::General,
            xess_installed: false,
        }
    }
}

impl UpscaleSettings {
    /// 实际用的渲染比例，百分比。
    pub fn scale(&self) -> u8 {
        self.scale.unwrap_or(self.auto_scale)
    }

    /// 是否用时域超分补细节。玩家没选过时，比例低于 100 就打开；
    /// 比例为 100 时它只起抗锯齿作用，光影要靠它抗锯齿时才默认打开。
    pub fn temporal(&self) -> bool {
        let lowered = AUTO && self.scale() < SCALE.1;
        self.temporal.unwrap_or(self.needs_smoothing || lowered)
    }

    /// 该用的算法：库文件不在时按通用算法，选择仍然保留。
    /// 替玩家打开抗锯齿时用自研的，它在哪种显卡上都能用。
    pub fn method(&self) -> UpscaleMethod {
        match self.method {
            _ if self.temporal.is_none() && self.needs_smoothing => UpscaleMethod::Own,
            UpscaleMethod::XessSr if !self.xess_installed => UpscaleMethod::General,
            method => method,
        }
    }

    /// 降低了比例却没开超分，画面会发糊。
    pub(crate) fn blurry(&self) -> bool {
        self.scale() < SCALE.1 && !self.temporal()
    }

    pub(super) fn toggle(&mut self) {
        self.temporal = Some(!self.temporal());
    }

    pub(super) fn toggle_method(&mut self) {
        // 玩家动手选了算法，开关也跟着定下来，不再替他做主。
        let (on, now) = (self.temporal(), self.method());
        self.temporal = Some(on);
        self.method = match now {
            UpscaleMethod::General => UpscaleMethod::Own,
            UpscaleMethod::Own if self.xess_installed => UpscaleMethod::XessSr,
            UpscaleMethod::Own | UpscaleMethod::XessSr => UpscaleMethod::General,
        };
    }

    pub(super) fn clamped(mut self) -> Self {
        self.scale = self.scale.map(|s| s.clamp(SCALE.0, SCALE.1));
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
            Field::RenderScale => {
                let step = self.scale.map_or(STEPS, |s| (s - SCALE.0) / SCALE.2);
                Some(f32::from(step) / f32::from(STEPS))
            }
            Field::Upscale => Some(f32::from(self.temporal())),
            Field::UpscaleMethod => Some(f32::from(self.method() != UpscaleMethod::General)),
            Field::Sharpness => Some(self.sharpness),
            _ => None,
        }
    }

    /// 按滑块位置写入，返回字段是否归这里管。
    pub(super) fn set_fraction(&mut self, f: Field, t: f32) -> bool {
        match f {
            Field::RenderScale => {
                let step = (t * f32::from(STEPS)).round() as u8;
                self.scale = (step < STEPS).then(|| SCALE.0 + step * SCALE.2);
            }
            Field::Sharpness => self.sharpness = (t * 20.0).round() / 20.0,
            Field::Upscale | Field::UpscaleMethod => {}
            _ => return false,
        }
        true
    }

    pub(super) fn value_text(&self, f: Field) -> Option<String> {
        match f {
            Field::RenderScale => Some(match self.scale {
                Some(scale) => format!("{scale}%"),
                None => crate::i18n::tr_args(
                    "settings.val.scale_auto",
                    &[("scale", &self.auto_scale.to_string())],
                ),
            }),
            Field::Upscale => Some(crate::i18n::tr(if self.temporal() {
                "settings.val.on"
            } else {
                "settings.val.off"
            })),
            Field::UpscaleMethod => Some(crate::i18n::tr(match self.method() {
                UpscaleMethod::General => "settings.val.upscale_general",
                UpscaleMethod::Own => "settings.val.upscale_own",
                UpscaleMethod::XessSr => "settings.val.upscale_xess",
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
        for scale in (SCALE.0..=SCALE.1).step_by(usize::from(SCALE.2)) {
            s.upscale.scale = Some(scale);
            let t = s.fraction(Field::RenderScale);
            s.upscale.scale = Some(50);
            s.set_fraction(Field::RenderScale, t);
            assert_eq!(s.upscale.scale, Some(scale));
        }
        let s = Settings::from_json(r#"{"upscale": {"scale": 7, "sharpness": 9}}"#).unwrap();
        assert_eq!((s.upscale.scale, s.upscale.sharpness), (Some(35), 1.0));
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
        s.upscale.scale = Some(65);
        assert_eq!(s.upscale.temporal(), AUTO);
        assert_eq!(s.upscale.blurry(), !AUTO);
        s.upscale.temporal = Some(true);
        s.toggle(Field::Upscale);
        s.upscale.scale = Some(50);
        assert!(!s.upscale.temporal() && s.upscale.blurry());
        let back = Settings::from_json(&s.to_json()).unwrap();
        assert_eq!(back.upscale, s.upscale);
    }

    #[test]
    fn automatic_scale_follows_the_client_and_survives_saving() {
        let mut s = Settings::default();
        assert_eq!(s.upscale.scale, Some(100), "没选过时仍是原生分辨率");
        s.set_fraction(Field::RenderScale, 1.0);
        assert_eq!((s.upscale.scale, s.upscale.scale()), (None, 100));
        assert!(!s.upscale.temporal());
        s.upscale.auto_scale = 67;
        assert_eq!(s.upscale.scale(), 67);
        assert_eq!(s.upscale.temporal(), AUTO);
        assert_eq!(s.fraction(Field::RenderScale), 1.0);
        let back = Settings::from_json(&s.to_json()).unwrap();
        assert_eq!((back.upscale.scale, back.upscale.auto_scale), (None, 100));
    }

    #[test]
    fn the_method_is_kept_by_name_but_needs_its_library() {
        let mut s = Settings::default();
        s.toggle(Field::UpscaleMethod);
        assert_eq!(s.upscale.method(), UpscaleMethod::Own);
        assert!(s.to_json().contains("\"own\""));
        assert_eq!(
            Settings::from_json(&s.to_json()).unwrap().upscale,
            s.upscale
        );
        s.toggle(Field::UpscaleMethod);
        assert_eq!(s.upscale.method, UpscaleMethod::General, "没有库文件时跳过");

        s.upscale.xess_installed = true;
        s.toggle(Field::UpscaleMethod);
        s.toggle(Field::UpscaleMethod);
        assert!(s.to_json().contains("xess_sr"));
        let mut back = Settings::from_json(&s.to_json()).unwrap();
        assert_eq!(back.upscale.method, UpscaleMethod::XessSr);
        assert_eq!(back.upscale.method(), UpscaleMethod::General);
        back.upscale.xess_installed = true;
        assert_eq!(back.upscale.method(), UpscaleMethod::XessSr);
        back.toggle(Field::UpscaleMethod);
        assert_eq!(back.upscale.method, UpscaleMethod::General);
        let s = Settings::from_json(r#"{"upscale": {"method": "later"}}"#).unwrap();
        assert_eq!(s.upscale.method, UpscaleMethod::General);
    }

    #[test]
    fn smoothing_is_on_when_the_shaders_need_it_until_the_player_chooses() {
        let mut u = UpscaleSettings {
            needs_smoothing: true,
            ..Default::default()
        };
        assert!(u.temporal());
        assert_eq!(u.method(), UpscaleMethod::Own);
        // 换算法就是玩家在做主，开关保持打开。
        u.toggle_method();
        assert_eq!(
            (u.temporal, u.method()),
            (Some(true), UpscaleMethod::General)
        );
        u.toggle();
        assert!(!u.temporal());
        u = UpscaleSettings::default();
        assert!(!u.temporal(), "其他档位照旧");
    }
}
