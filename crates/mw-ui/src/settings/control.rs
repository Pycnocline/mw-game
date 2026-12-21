//! 设置项与滑块/开关控件之间的映射。

use super::audio::SoundChannel;
use super::{Field, Settings, ShaderTier, FPS_CAPS, MAX_THREADS, MAX_VIEW_CHUNKS};
use crate::keybinds::accessibility::HoldMode;

fn flip_hold(mode: &mut HoldMode) {
    *mode = match *mode {
        HoldMode::Hold => HoldMode::Toggle,
        HoldMode::Toggle => HoldMode::Hold,
    };
}

fn mode_text(mode: HoldMode) -> String {
    crate::i18n::tr(match mode {
        HoldMode::Hold => "settings.val.hold",
        HoldMode::Toggle => "settings.val.toggle",
    })
}

fn audio_channel(f: Field) -> Option<SoundChannel> {
    match f {
        Field::AudioMusic => Some(SoundChannel::Music),
        Field::AudioAmbient => Some(SoundChannel::Ambient),
        Field::AudioBlocks => Some(SoundChannel::Blocks),
        Field::AudioMovement => Some(SoundChannel::Movement),
        Field::AudioCreatures => Some(SoundChannel::Creatures),
        Field::AudioUi => Some(SoundChannel::Ui),
        _ => None,
    }
}

const VIEW_SPAN: f32 = (MAX_VIEW_CHUNKS - 2) as f32;

fn view_fraction(v: u32) -> f32 {
    (v as f32 - 2.0) / VIEW_SPAN
}

fn view_at(t: f32) -> u32 {
    (2.0 + t * VIEW_SPAN).round() as u32
}

/// 线程滑块的右端：至少 64，逻辑核更多的机器按核数。
fn thread_slider_max() -> u32 {
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    (cores as u32).clamp(64, MAX_THREADS)
}

fn thread_fraction(v: u32) -> f32 {
    ((v.max(1) - 1) as f32 / (thread_slider_max() - 1) as f32).min(1.0)
}

fn threads_at(t: f32) -> u32 {
    (1.0 + t * (thread_slider_max() - 1) as f32).round() as u32
}

impl Settings {
    /// 该设置项是否为布尔开关。
    pub fn is_toggle(f: Field) -> bool {
        matches!(
            f,
            Field::Vsync
                | Field::Upscale
                | Field::ShowFps
                | Field::LookPanel
                | Field::AdvancedTips
                | Field::DevProbe
                | Field::ThreadAuto
                | Field::MuteUnfocused
                | Field::Language
                | Field::SneakMode
                | Field::SprintMode
                | Field::InvertMouseY
                | Field::InvertPadY
                | Field::ToggleAttack
                | Field::ToggleUse
        )
    }

    /// 翻转布尔开关设置项。
    pub fn toggle(&mut self, f: Field) {
        match f {
            Field::Vsync => self.vsync = !self.vsync,
            Field::Upscale => self.upscale.temporal = !self.upscale.temporal,
            Field::ShowFps => self.show_fps = !self.show_fps,
            Field::LookPanel => self.look_panel = !self.look_panel,
            Field::AdvancedTips => self.advanced_tips = !self.advanced_tips,
            Field::DevProbe => self.dev_probe = !self.dev_probe,
            Field::ThreadAuto => self.thread_auto = !self.thread_auto,
            Field::MuteUnfocused => self.audio.mute_unfocused = !self.audio.mute_unfocused,
            Field::Language => {
                self.locale = if self.locale == crate::i18n::DEFAULT_LOCALE {
                    "en_us".to_owned()
                } else {
                    super::default_locale()
                };
            }
            Field::SneakMode => flip_hold(&mut self.accessibility.sneak_mode),
            Field::SprintMode => flip_hold(&mut self.accessibility.sprint_mode),
            Field::InvertMouseY => {
                self.accessibility.invert_mouse_y = !self.accessibility.invert_mouse_y
            }
            Field::InvertPadY => self.accessibility.invert_pad_y = !self.accessibility.invert_pad_y,
            Field::ToggleAttack => {
                self.accessibility.toggle_attack = !self.accessibility.toggle_attack
            }
            Field::ToggleUse => self.accessibility.toggle_use = !self.accessibility.toggle_use,
            _ => {}
        }
    }

    /// 滑块位置，0 至 1。开关返回 0 或 1。
    pub fn fraction(&self, f: Field) -> f32 {
        if let Some(ch) = audio_channel(f) {
            return self.audio.channel_volume(ch);
        }
        if let Some(t) = self.upscale.fraction(f) {
            return t;
        }
        match f {
            Field::RenderDistance => view_fraction(self.render_distance),
            Field::DetailDistance => view_fraction(self.detail_distance),
            Field::Fov => (self.fov - 50.0) / 60.0,
            Field::Sensitivity => (self.sensitivity - 0.1) / 2.9,
            Field::GuiScale => self.gui_scale.round().clamp(0.0, 3.0) / 3.0,
            Field::Volume => self.master_volume,
            Field::MuteUnfocused => self.audio.mute_unfocused as u8 as f32,
            Field::Vsync => self.vsync as u8 as f32,
            Field::Shaders => self.shaders.fraction(),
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
            Field::ThreadAuto => self.thread_auto as u8 as f32,
            Field::SimThreads => thread_fraction(self.sim_threads),
            Field::ChunkThreads => thread_fraction(self.chunk_threads),
            Field::Language => (self.locale == "en_us") as u8 as f32,
            Field::SneakMode => (self.accessibility.sneak_mode == HoldMode::Toggle) as u8 as f32,
            Field::SprintMode => (self.accessibility.sprint_mode == HoldMode::Toggle) as u8 as f32,
            Field::InvertMouseY => self.accessibility.invert_mouse_y as u8 as f32,
            Field::InvertPadY => self.accessibility.invert_pad_y as u8 as f32,
            Field::ToggleAttack => self.accessibility.toggle_attack as u8 as f32,
            Field::ToggleUse => self.accessibility.toggle_use as u8 as f32,
            Field::StickDeadzone => (self.accessibility.stick_deadzone / 0.5).clamp(0.0, 1.0),
            Field::TriggerThreshold => {
                ((self.accessibility.trigger_threshold - 0.1) / 0.85).clamp(0.0, 1.0)
            }
            Field::AudioMusic
            | Field::AudioAmbient
            | Field::AudioBlocks
            | Field::AudioMovement
            | Field::AudioCreatures
            | Field::AudioUi
            | Field::RenderScale
            | Field::Upscale
            | Field::Sharpness => unreachable!("handled above"),
        }
    }

    /// 按 0..=1 的滑块比例写入设置值（按步长取整）。
    pub fn set_fraction(&mut self, f: Field, t: f32) {
        let t = t.clamp(0.0, 1.0);
        if let Some(ch) = audio_channel(f) {
            self.audio.set_channel_volume(ch, (t * 20.0).round() / 20.0);
            return;
        }
        if self.upscale.set_fraction(f, t) {
            return;
        }
        match f {
            Field::RenderDistance => self.render_distance = view_at(t),
            Field::DetailDistance => self.detail_distance = view_at(t),
            Field::Fov => self.fov = (50.0 + t * 60.0).round(),
            Field::Sensitivity => self.sensitivity = ((0.1 + t * 2.9) * 20.0).round() / 20.0,
            // 四档：自动、1×、2×、3×。
            Field::GuiScale => self.gui_scale = (t * 3.0).round(),
            Field::Volume => self.master_volume = (t * 20.0).round() / 20.0,
            Field::Shaders => self.shaders = ShaderTier::at(t),
            Field::FpsCap => {
                let i = (t * (FPS_CAPS.len() - 1) as f32).round() as usize;
                self.fps_cap = FPS_CAPS[i];
            }
            Field::StickDeadzone => {
                self.accessibility.stick_deadzone = ((t * 0.5) * 100.0).round() / 100.0;
            }
            Field::TriggerThreshold => {
                self.accessibility.trigger_threshold = ((0.1 + t * 0.85) * 100.0).round() / 100.0;
            }
            Field::SimThreads => self.sim_threads = threads_at(t),
            Field::ChunkThreads => self.chunk_threads = threads_at(t),
            Field::Vsync
            | Field::ShowFps
            | Field::LookPanel
            | Field::AdvancedTips
            | Field::DevProbe
            | Field::ThreadAuto
            | Field::MuteUnfocused
            | Field::Language
            | Field::SneakMode
            | Field::SprintMode
            | Field::InvertMouseY
            | Field::InvertPadY
            | Field::ToggleAttack
            | Field::ToggleUse => {}
            Field::AudioMusic
            | Field::AudioAmbient
            | Field::AudioBlocks
            | Field::AudioMovement
            | Field::AudioCreatures
            | Field::AudioUi
            | Field::RenderScale
            | Field::Upscale
            | Field::Sharpness => unreachable!("handled above"),
        }
    }

    /// 面向玩家展示的当前值文本。
    pub fn value_text(&self, f: Field) -> String {
        if let Some(ch) = audio_channel(f) {
            return format!("{}%", (self.audio.channel_volume(ch) * 100.0).round());
        }
        if let Some(text) = self.upscale.value_text(f) {
            return text;
        }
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
            Field::MuteUnfocused => on_off(self.audio.mute_unfocused),
            Field::FpsCap => match self.fps_cap {
                0 => crate::i18n::tr("settings.val.unlimited"),
                n => format!("{n}"),
            },
            Field::Vsync => on_off(self.vsync),
            Field::Shaders => crate::i18n::tr(self.shaders.label_key()),
            Field::ShowFps => on_off(self.show_fps),
            Field::LookPanel => on_off(self.look_panel),
            Field::AdvancedTips => on_off(self.advanced_tips),
            Field::DevProbe => on_off(self.dev_probe),
            Field::ThreadAuto => crate::i18n::tr(if self.thread_auto {
                "settings.val.auto"
            } else {
                "settings.val.manual"
            }),
            Field::SimThreads => format!("{}", self.sim_threads),
            Field::ChunkThreads => format!("{}", self.chunk_threads),
            Field::Language => match self.locale.as_str() {
                "zh_cn" => crate::i18n::tr("settings.lang.zh_cn"),
                "en_us" => crate::i18n::tr("settings.lang.en_us"),
                other => other.to_owned(),
            },
            Field::SneakMode => mode_text(self.accessibility.sneak_mode),
            Field::SprintMode => mode_text(self.accessibility.sprint_mode),
            Field::InvertMouseY => on_off(self.accessibility.invert_mouse_y),
            Field::InvertPadY => on_off(self.accessibility.invert_pad_y),
            Field::ToggleAttack => on_off(self.accessibility.toggle_attack),
            Field::ToggleUse => on_off(self.accessibility.toggle_use),
            Field::StickDeadzone => format!("{:.2}", self.accessibility.stick_deadzone),
            Field::TriggerThreshold => format!("{:.2}", self.accessibility.trigger_threshold),
            Field::AudioMusic
            | Field::AudioAmbient
            | Field::AudioBlocks
            | Field::AudioMovement
            | Field::AudioCreatures
            | Field::AudioUi
            | Field::RenderScale
            | Field::Upscale
            | Field::Sharpness => unreachable!("handled above"),
        }
    }
}
