//! 界面语义音效（`mw_ui::UiSound`）到 `mw-audio` 提示的映射与 `egui` 控件辅助。

use super::Sfx;
use mw_audio::{Cue, Sound};
use mw_ui::UiSound;

/// 把 `UiSound` 语义事件映射为对应的 `mw-audio` 提示（含开关音高区分）。
pub fn ui_sound_cue(sound: UiSound) -> Cue {
    match sound {
        UiSound::Click => Cue::new(Sound::Click),
        UiSound::Back => Cue::new(Sound::ClickBack),
        UiSound::Tab => Cue::new(Sound::ClickTab),
        UiSound::Toggle(true) => Cue::new(Sound::ClickToggle).pitch(1.08),
        UiSound::Toggle(false) => Cue::new(Sound::ClickToggle).pitch(0.92),
        UiSound::Denied => Cue::new(Sound::ClickDenied),
        UiSound::Tick => Cue::new(Sound::ClickTick),
    }
}

/// 当 `egui` 控件本帧被点击或数值变化时，把语义音效压入待播放队列。
pub fn push_egui_sound(queue: &mut Vec<UiSound>, resp: &egui::Response, sound: UiSound) {
    if resp.clicked() || resp.changed() {
        queue.push(sound);
    }
}

impl Sfx {
    /// 播放一条界面语义音效（走 `Channel::Ui`，遵守音量、失焦静音与 `MW_MUTE`）。
    pub fn play_ui(&mut self, sound: UiSound) {
        self.emit(ui_sound_cue(sound));
    }

    /// 依次播放一批界面语义音效。
    pub fn play_ui_sounds(&mut self, sounds: impl IntoIterator<Item = UiSound>) {
        for sound in sounds {
            self.play_ui(sound);
        }
    }

    /// 在非游玩场景（标题、加载、性能页）推进混音器冷却与断线重连计时。
    pub fn tick_ui(&mut self, dt_ms: u32) {
        self.poll_reconnect();
        self.mixer.tick(dt_ms);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_audio::{Backend, Channel, Play, SoundTable};
    use mw_ui::{settings::audio::SoundChannel, Settings};
    use std::{cell::RefCell, rc::Rc};

    struct Log(Rc<RefCell<Vec<Play>>>);
    impl Backend for Log {
        fn play(&mut self, p: &Play) {
            self.0.borrow_mut().push(p.clone());
        }
    }

    fn rig() -> (Sfx, Rc<RefCell<Vec<Play>>>) {
        let log = Rc::new(RefCell::new(Vec::new()));
        let sfx = Sfx::new(SoundTable::default(), Box::new(Log(log.clone())));
        (sfx, log)
    }

    #[test]
    fn ui_sounds_map_to_expected_cues_and_toggle_pitches() {
        let cases = [
            (UiSound::Click, Sound::Click, 1.0),
            (UiSound::Back, Sound::ClickBack, 1.0),
            (UiSound::Tab, Sound::ClickTab, 1.0),
            (UiSound::Toggle(true), Sound::ClickToggle, 1.08),
            (UiSound::Toggle(false), Sound::ClickToggle, 0.92),
            (UiSound::Denied, Sound::ClickDenied, 1.0),
            (UiSound::Tick, Sound::ClickTick, 1.0),
        ];
        for (ev, expected_sound, expected_pitch) in cases {
            let cue = ui_sound_cue(ev);
            assert_eq!(cue.sound, expected_sound);
            assert_eq!(cue.sound.channel(), Channel::Ui);
            assert!((cue.pitch - expected_pitch).abs() < 1e-4);
        }
    }

    #[test]
    fn ui_volume_zero_and_mute_unfocused_silence_clicks() {
        let (mut sfx, log) = rig();
        let mut settings = Settings::default();
        settings.audio.set_channel_volume(SoundChannel::Ui, 0.0);
        sfx.apply_settings(&settings);
        sfx.play_ui(UiSound::Click);
        assert!(log.borrow().is_empty(), "UI 音量为 0 时应静默");

        settings.audio.set_channel_volume(SoundChannel::Ui, 1.0);
        settings.audio.mute_unfocused = true;
        sfx.apply_settings(&settings);
        sfx.set_focused(false);
        sfx.tick_ui(200);
        sfx.play_ui(UiSound::Back);
        assert!(log.borrow().is_empty(), "失焦静音开启且失焦时应静默");

        sfx.set_focused(true);
        sfx.tick_ui(200);
        sfx.play_ui(UiSound::Back);
        assert_eq!(log.borrow().len(), 1);
        assert_eq!(log.borrow()[0].sound, Some(Sound::ClickBack));
    }

    #[test]
    fn mw_mute_open_never_panics_or_probes_devices() {
        std::env::set_var("MW_MUTE", "1");
        assert!(Sfx::list_output_devices().is_empty());
        let mut sfx = Sfx::open_with_device(None, Some("nonexistent-device"));
        sfx.play_ui_sounds([UiSound::Click, UiSound::Back, UiSound::Tick]);
        assert_eq!(sfx.current_device(), None);
        assert!(sfx.switch_device(Some("other")).is_ok());
    }
}
