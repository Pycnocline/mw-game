//! 设置项当前值的显示文本。

use super::control::audio_channel;
use super::{Field, Settings};
use crate::keybinds::accessibility::HoldMode;

fn mode_text(mode: HoldMode) -> String {
    crate::i18n::tr(match mode {
        HoldMode::Hold => "settings.val.hold",
        HoldMode::Toggle => "settings.val.toggle",
    })
}

impl Settings {
    /// 面向玩家展示的当前值文本。
    pub fn value_text(&self, f: Field) -> String {
        if let Some(ch) = audio_channel(f) {
            return format!("{}%", (self.audio.channel_volume(ch) * 100.0).round());
        }
        if let Some(text) = self
            .upscale
            .value_text(f)
            .or_else(|| self.appearance.value_text(f))
        {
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
            Field::SimulationDistance => crate::i18n::tr_args(
                "settings.val.chunks",
                &[("count", &self.simulation_distance.to_string())],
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
            Field::Glow => on_off(self.glow),
            Field::GlobalLight => on_off(self.global_light),
            Field::DepthBlur => on_off(self.depth_blur),
            Field::Shaders => crate::i18n::tr(self.shaders.label_key()),
            Field::GroundCover => crate::i18n::tr(self.ground_cover.label_key()),
            Field::Particles => crate::i18n::tr(self.particles.label_key()),
            Field::BlockPack => crate::i18n::tr(self.block_pack.label_key()),
            Field::ShowFps => on_off(self.show_fps),
            Field::BushyLeaves => on_off(self.bushy_leaves),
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
            Field::VehicleTilt => on_off(self.accessibility.vehicle_tilt),
            Field::BlastShake => on_off(self.accessibility.blast_shake),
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
            | Field::UpscaleMethod
            | Field::FrameGen
            | Field::Sharpness
            | Field::UiStyle
            | Field::UiBrightness => unreachable!("handled above"),
        }
    }
}
