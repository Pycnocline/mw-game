//! 音频输出后端包装：在支持热回退与限频重连的声卡后端与通用 `Backend`（如无声测试后端）之间分派。

use mw_audio::{Backend, Play};

/// 不出声的后端。
pub struct Silent;

impl Backend for Silent {
    fn play(&mut self, _: &Play) {}
}

pub(super) enum AudioBackend {
    Device(Box<mw_audio_out::FallbackSpeaker>),
    Custom(Box<dyn Backend>),
}

impl AudioBackend {
    pub(super) fn current_device(&self) -> Option<&str> {
        match self {
            Self::Device(s) => s.current_device(),
            Self::Custom(_) => None,
        }
    }

    pub(super) fn switch_device(&mut self, device: Option<&str>) -> Result<(), String> {
        match self {
            Self::Device(s) => s.switch_device(device),
            Self::Custom(_) => Ok(()),
        }
    }

    pub(super) fn poll_reconnect(&mut self) -> bool {
        match self {
            Self::Device(s) => s.poll_reconnect(),
            Self::Custom(_) => false,
        }
    }
}

impl Backend for AudioBackend {
    fn play(&mut self, play: &Play) {
        match self {
            Self::Device(s) => s.play(play),
            Self::Custom(b) => b.play(play),
        }
    }

    fn take_notice(&mut self) -> Option<String> {
        match self {
            Self::Device(s) => s.take_notice(),
            Self::Custom(b) => b.take_notice(),
        }
    }
}
