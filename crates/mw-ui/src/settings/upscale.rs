//! 渲染比例、超分与插帧。界面始终按原生分辨率绘制，这里只管场景。

use super::{Field, FrameGenLive};
use serde::{Deserialize, Serialize};

/// 渲染比例的范围和步长，百分比。
const SCALE: (u8, u8, u8) = (35, 100, 5);
/// 滑块的格数：每档比例一格，最右边再加一格“自动”。
const STEPS: u8 = (SCALE.1 - SCALE.0) / SCALE.2 + 1;
/// 降低渲染比例时是否默认打开超分。
const AUTO: bool = true;

/// 时域超分用哪种算法。存盘用名字，认不出的名字按自研的。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", from = "String")]
pub enum UpscaleMethod {
    /// 各家显卡都能用的算法。
    General,
    /// 自研的，按方块世界定制；静止画面更清楚，也更快，通用算法用不了的电脑也能用。
    #[default]
    Own,
    /// XeSS-SR，要玩家自己把库文件放到游戏旁边。
    XessSr,
    /// 实验性时域模型，每边固定放大两倍。
    Ai,
}

impl From<String> for UpscaleMethod {
    fn from(name: String) -> Self {
        match name.as_str() {
            "ai" => Self::Ai,
            "general" => Self::General,
            "xess_sr" => Self::XessSr,
            _ => Self::Own,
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
    /// 玩家是否打开插帧；实际取值见 [`Self::generating`]。
    pub generate: bool,
    /// 游戏旁边有没有 XeSS-SR 的库文件，由客户端读设置时填。没有就选不到它。
    #[serde(skip)]
    pub xess_installed: bool,
    /// 插帧此刻的状况，由客户端每帧填；不在世界里或没开时为 `None`。
    #[serde(skip)]
    pub live: Option<FrameGenLive>,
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
            method: UpscaleMethod::Own,
            generate: false,
            xess_installed: false,
            live: None,
        }
    }
}

impl UpscaleSettings {
    /// AI 只支持每边两倍放大。切走或关掉超分时恢复玩家原来的渲染比例。
    pub fn ai_active(&self) -> bool {
        self.method == UpscaleMethod::Ai && self.temporal != Some(false)
    }

    fn selected_scale(&self) -> Option<u8> {
        if self.ai_active() {
            Some(50)
        } else {
            self.scale
        }
    }

    /// AI 不用旧算法的锐化和插帧。保留存盘值，切回旧算法时再用。
    pub(crate) fn locked(&self, field: Field) -> bool {
        match field {
            Field::RenderScale => self.ai_active(),
            Field::FrameGen | Field::Sharpness => self.method == UpscaleMethod::Ai,
            _ => false,
        }
    }

    /// 当前算法实际用的锐化强度。
    pub fn sharpness(&self) -> f32 {
        if self.locked(Field::Sharpness) {
            0.
        } else {
            self.sharpness
        }
    }

    /// 实际用的渲染比例，百分比。
    pub fn scale(&self) -> u8 {
        self.selected_scale().unwrap_or(self.auto_scale)
    }

    /// 是否用时域超分补细节。玩家没选过时，比例低于 100 就打开；
    /// 比例为 100 时它只起抗锯齿作用，光影要靠它抗锯齿时才默认打开。
    pub fn temporal(&self) -> bool {
        let lowered = AUTO && self.scale() < SCALE.1;
        self.temporal.unwrap_or(self.needs_smoothing || lowered)
    }

    /// 该用的算法：库文件不在时按自研的，选择仍然保留。
    /// 替玩家打开抗锯齿时用自研的，它在哪种显卡上都能用。
    pub fn method(&self) -> UpscaleMethod {
        match self.method {
            UpscaleMethod::Ai => UpscaleMethod::Ai,
            _ if self.temporal.is_none() && self.needs_smoothing => UpscaleMethod::Own,
            UpscaleMethod::XessSr if !self.xess_installed => UpscaleMethod::Own,
            method => method,
        }
    }

    /// 是否插帧。生成画面要用超分的运动信息，超分关着时不插。
    pub fn generating(&self) -> bool {
        self.generate && self.temporal() && !self.locked(Field::FrameGen)
    }

    /// 打开插帧时连超分一起打开。
    pub(super) fn toggle_generate(&mut self) {
        if self.locked(Field::FrameGen) {
            return;
        }
        self.generate = !self.generating();
        if self.generate && !self.temporal() {
            self.temporal = Some(true);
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
        self.method = match now {
            UpscaleMethod::General => UpscaleMethod::Ai,
            UpscaleMethod::Ai => UpscaleMethod::Own,
            UpscaleMethod::Own if self.xess_installed => UpscaleMethod::XessSr,
            UpscaleMethod::Own | UpscaleMethod::XessSr => UpscaleMethod::General,
        };
        self.temporal = Some(on || self.method == UpscaleMethod::Ai);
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
                let step = self
                    .selected_scale()
                    .map_or(STEPS, |s| (s - SCALE.0) / SCALE.2);
                Some(f32::from(step) / f32::from(STEPS))
            }
            Field::Upscale => Some(f32::from(self.temporal())),
            Field::FrameGen => Some(f32::from(self.generating())),
            Field::UpscaleMethod => Some(f32::from(self.method() != UpscaleMethod::General)),
            Field::Sharpness => Some(self.sharpness()),
            _ => None,
        }
    }

    /// 按滑块位置写入，返回字段是否归这里管。
    pub(super) fn set_fraction(&mut self, f: Field, t: f32) -> bool {
        if self.locked(f) {
            return true;
        }
        match f {
            Field::RenderScale => {
                let step = (t * f32::from(STEPS)).round() as u8;
                self.scale = (step < STEPS).then(|| SCALE.0 + step * SCALE.2);
            }
            Field::Sharpness => self.sharpness = (t * 20.0).round() / 20.0,
            Field::Upscale | Field::UpscaleMethod | Field::FrameGen => {}
            _ => return false,
        }
        true
    }

    pub(super) fn value_text(&self, f: Field) -> Option<String> {
        match f {
            Field::RenderScale => Some(match self.selected_scale() {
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
            Field::FrameGen => Some(match (self.generating(), self.live) {
                (false, _) => crate::i18n::tr("settings.val.off"),
                (true, None) => crate::i18n::tr("settings.val.on"),
                (true, Some(live)) => live.brief(),
            }),
            Field::UpscaleMethod => Some(crate::i18n::tr(match self.method() {
                UpscaleMethod::Ai => "settings.val.upscale_ai",
                UpscaleMethod::General => "settings.val.upscale_general",
                UpscaleMethod::Own => "settings.val.upscale_own",
                UpscaleMethod::XessSr => "settings.val.upscale_xess",
            })),
            Field::Sharpness if self.locked(f) => Some(crate::i18n::tr("settings.val.off")),
            Field::Sharpness => Some(format!("{}%", (self.sharpness * 100.0).round())),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
