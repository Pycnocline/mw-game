pub mod audio;

use serde::{Deserialize, Serialize};

fn default_locale() -> String {
    crate::i18n::DEFAULT_LOCALE.to_owned()
}

/// 玩家设置。缺失的字段取默认值，越界的值会被收回范围，旧文件仍可读取。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// 当前界面语言标识（例如 `zh_cn`、`en_us`）。
    #[serde(default = "default_locale")]
    pub locale: String,
    /// 视距，区块数。
    pub render_distance: u32,
    /// 细节距离，区块数：这个范围内用完整网格，更远的按距离合并成粗网格。
    pub detail_distance: u32,
    /// 垂直视野，度。
    pub fov: f32,
    pub sensitivity: f32,
    /// 界面缩放；0 为自动，按窗口大小选放得下的最大整数倍。
    pub gui_scale: f32,
    pub master_volume: f32,
    pub vsync: bool,
    /// 帧率上限；0 为不限。
    pub fps_cap: u32,
    pub show_fps: bool,
    /// 准星信息面板：看着方块、机器或掉落物时在屏幕上方显示名称、id 等。
    pub look_panel: bool,
    /// 物品悬停提示里加“高级信息”：id、类别、堆叠上限。
    pub advanced_tips: bool,
    /// 开发者探针：开放本机只读诊断接口，下次启动生效。
    pub dev_probe: bool,
    /// 按键绑定。
    pub keys: crate::keybinds::KeyBinds,
    /// 音频分类音量与失焦静音设置。
    pub audio: audio::AudioSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            locale: default_locale(),
            render_distance: 12,
            detail_distance: 10,
            fov: 75.0,
            sensitivity: 1.0,
            gui_scale: 0.0,
            master_volume: 0.8,
            vsync: true,
            fps_cap: 0,
            show_fps: false,
            look_panel: true,
            advanced_tips: false,
            dev_probe: false,
            keys: Default::default(),
            audio: audio::AudioSettings::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    RenderDistance,
    DetailDistance,
    Fov,
    Sensitivity,
    GuiScale,
    Volume,
    Vsync,
    FpsCap,
    ShowFps,
    LookPanel,
    AdvancedTips,
    DevProbe,
    Language,
}

/// 帧率上限的档位，最后一档 0 表示不限。
pub const FPS_CAPS: [u32; 9] = [30, 60, 90, 120, 144, 165, 240, 360, 0];

pub const FIELDS: [(Field, &str); 13] = [
    (Field::RenderDistance, "settings.field.render_distance"),
    (Field::DetailDistance, "settings.field.detail_distance"),
    (Field::Fov, "settings.field.fov"),
    (Field::Sensitivity, "settings.field.sensitivity"),
    (Field::GuiScale, "settings.field.gui_scale"),
    (Field::Volume, "settings.field.volume"),
    (Field::Vsync, "settings.field.vsync"),
    (Field::FpsCap, "settings.field.fps_cap"),
    (Field::ShowFps, "settings.field.show_fps"),
    (Field::LookPanel, "settings.field.look_panel"),
    (Field::AdvancedTips, "settings.field.advanced_tips"),
    (Field::DevProbe, "settings.field.dev_probe"),
    (Field::Language, "settings.field.language"),
];

impl Settings {
    pub fn clamped(mut self) -> Self {
        self.locale = crate::i18n::Locale::parse(&self.locale)
            .map_or_else(|_| default_locale(), |l| l.as_str().to_owned());
        self.render_distance = self.render_distance.clamp(2, 32);
        self.detail_distance = self.detail_distance.clamp(2, 32);
        self.fov = self.fov.clamp(50.0, 110.0);
        self.sensitivity = self.sensitivity.clamp(0.1, 3.0);
        if self.gui_scale > 0.0 {
            self.gui_scale = self.gui_scale.clamp(1.0, 3.0);
        } else {
            self.gui_scale = 0.0;
        }
        self.master_volume = self.master_volume.clamp(0.0, 1.0);
        self.audio = self.audio.clamped();
        if !FPS_CAPS.contains(&self.fps_cap) {
            self.fps_cap = 0;
        }
        self
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("settings must be serializable")
    }

    /// 文件损坏时返回错误，由调用方决定是否改用默认值。
    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str::<Settings>(text).map(Settings::clamped)
    }

    pub fn is_toggle(f: Field) -> bool {
        matches!(
            f,
            Field::Vsync
                | Field::ShowFps
                | Field::LookPanel
                | Field::AdvancedTips
                | Field::DevProbe
                | Field::Language
        )
    }

    pub fn toggle(&mut self, f: Field) {
        match f {
            Field::Vsync => self.vsync = !self.vsync,
            Field::ShowFps => self.show_fps = !self.show_fps,
            Field::LookPanel => self.look_panel = !self.look_panel,
            Field::AdvancedTips => self.advanced_tips = !self.advanced_tips,
            Field::DevProbe => self.dev_probe = !self.dev_probe,
            Field::Language => {
                self.locale = if self.locale == crate::i18n::DEFAULT_LOCALE {
                    "en_us".to_owned()
                } else {
                    default_locale()
                };
            }
            _ => {}
        }
    }

    /// 滑块位置，0 至 1。开关返回 0 或 1。
    pub fn fraction(&self, f: Field) -> f32 {
        match f {
            Field::RenderDistance => (self.render_distance as f32 - 2.0) / 30.0,
            Field::DetailDistance => (self.detail_distance as f32 - 2.0) / 30.0,
            Field::Fov => (self.fov - 50.0) / 60.0,
            Field::Sensitivity => (self.sensitivity - 0.1) / 2.9,
            Field::GuiScale => self.gui_scale.round().clamp(0.0, 3.0) / 3.0,
            Field::Volume => self.master_volume,
            Field::Vsync => self.vsync as u8 as f32,
            Field::FpsCap => {
                let i = FPS_CAPS
                    .iter()
                    .position(|c| *c == self.fps_cap)
                    .unwrap_or(FPS_CAPS.len() - 1);
                i as f32 / (FPS_CAPS.len() - 1) as f32
            }
            Field::ShowFps => self.show_fps as u8 as f32,
            Field::LookPanel => self.look_panel as u8 as f32,
            Field::AdvancedTips => self.advanced_tips as u8 as f32,
            Field::DevProbe => self.dev_probe as u8 as f32,
            Field::Language => (self.locale == "en_us") as u8 as f32,
        }
    }

    pub fn set_fraction(&mut self, f: Field, t: f32) {
        let t = t.clamp(0.0, 1.0);
        match f {
            Field::RenderDistance => self.render_distance = (2.0 + t * 30.0).round() as u32,
            Field::DetailDistance => self.detail_distance = (2.0 + t * 30.0).round() as u32,
            Field::Fov => self.fov = (50.0 + t * 60.0).round(),
            Field::Sensitivity => self.sensitivity = ((0.1 + t * 2.9) * 20.0).round() / 20.0,
            // 四档：自动、1×、2×、3×。
            Field::GuiScale => self.gui_scale = (t * 3.0).round(),
            Field::Volume => self.master_volume = (t * 20.0).round() / 20.0,
            Field::FpsCap => {
                let i = (t * (FPS_CAPS.len() - 1) as f32).round() as usize;
                self.fps_cap = FPS_CAPS[i];
            }
            Field::Vsync
            | Field::ShowFps
            | Field::LookPanel
            | Field::AdvancedTips
            | Field::DevProbe
            | Field::Language => {}
        }
    }

    pub fn value_text(&self, f: Field) -> String {
        let on_off = |on: bool| {
            crate::i18n::tr(if on {
                "settings.val.on"
            } else {
                "settings.val.off"
            })
        };
        match f {
            Field::RenderDistance => crate::i18n::tr_args(
                "settings.val.chunks",
                &[("count", &self.render_distance.to_string())],
            ),
            Field::DetailDistance => crate::i18n::tr_args(
                "settings.val.chunks",
                &[("count", &self.detail_distance.to_string())],
            ),
            Field::Fov => format!("{}°", self.fov),
            Field::Sensitivity => format!("{:.2}", self.sensitivity),
            Field::GuiScale if self.gui_scale <= 0.0 => crate::i18n::tr("settings.val.auto"),
            Field::GuiScale => format!("{}×", self.gui_scale),
            Field::Volume => format!("{}%", (self.master_volume * 100.0).round()),
            Field::FpsCap => match self.fps_cap {
                0 => crate::i18n::tr("settings.val.unlimited"),
                n => format!("{n}"),
            },
            Field::Vsync => on_off(self.vsync),
            Field::ShowFps => on_off(self.show_fps),
            Field::LookPanel => on_off(self.look_panel),
            Field::AdvancedTips => on_off(self.advanced_tips),
            Field::DevProbe => on_off(self.dev_probe),
            Field::Language => match self.locale.as_str() {
                "zh_cn" => crate::i18n::tr("settings.lang.zh_cn"),
                "en_us" => crate::i18n::tr("settings.lang.en_us"),
                other => other.to_owned(),
            },
        }
    }
}

#[cfg(test)]
mod detail_tests {
    use super::*;

    #[test]
    fn detail_distance_slider_round_trips_and_is_clamped() {
        let mut s = Settings::default();
        for d in [2, 10, 32] {
            s.detail_distance = d;
            let t = s.fraction(Field::DetailDistance);
            s.detail_distance = 5;
            s.set_fraction(Field::DetailDistance, t);
            assert_eq!(s.detail_distance, d);
        }
        let s = Settings::from_json(r#"{"detail_distance": 99}"#).unwrap();
        assert_eq!(s.detail_distance, 32);
        assert_eq!(Settings::from_json("{}").unwrap().detail_distance, 10);
        assert_eq!(s.value_text(Field::DetailDistance), "32 区块");
    }
}

#[cfg(test)]
mod fps_cap_tests {
    use super::*;

    #[test]
    fn cap_slider_round_trips_every_step_and_bad_values_fall_back() {
        for cap in FPS_CAPS {
            let mut s = Settings {
                fps_cap: cap,
                ..Settings::default()
            };
            let t = s.fraction(Field::FpsCap);
            s.fps_cap = 1;
            s.set_fraction(Field::FpsCap, t);
            assert_eq!(s.fps_cap, cap);
        }
        let bad = Settings {
            fps_cap: 77,
            ..Settings::default()
        }
        .clamped();
        assert_eq!(bad.fps_cap, 0);
    }
}
