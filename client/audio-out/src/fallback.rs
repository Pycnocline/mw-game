//! 可热回退的音频后端：设备打开失败、切换失败或运行中断线时自动降级到无声模式，
//! 不会中断游戏主循环，并留下一条一次性提示供宿主界面展示。

use crate::Speaker;
use mw_audio::{Backend, Play};
use std::path::PathBuf;

/// 带设备切换、重连与无声热回退的音频后端。
pub struct FallbackSpeaker {
    inner: Option<Speaker>,
    pack: Option<PathBuf>,
    device: Option<String>,
    notice: Option<String>,
}

impl FallbackSpeaker {
    /// 打开指定设备（`None` 为默认设备）；失败时不报错崩溃，自动进入无声模式并记录提示。
    pub fn open(device: Option<&str>, pack: Option<PathBuf>) -> Self {
        let target = device.map(str::to_owned);
        match Speaker::open_named(device, pack.clone()) {
            Ok(speaker) => Self {
                inner: Some(speaker),
                pack,
                device: target,
                notice: None,
            },
            Err(err) => Self {
                inner: None,
                pack,
                device: target,
                notice: Some(format!("{err}，已回退到无声模式")),
            },
        }
    }

    /// 显式以无声模式创建，不探测系统声卡设备。
    pub fn silent(pack: Option<PathBuf>) -> Self {
        Self {
            inner: None,
            pack,
            device: None,
            notice: None,
        }
    }

    /// 切换输出设备；失败时释放旧流、自动回退到无声模式并写入提示。
    pub fn switch_device(&mut self, device: Option<&str>) -> Result<(), String> {
        self.device = device.map(str::to_owned);
        match Speaker::open_named(device, self.pack.clone()) {
            Ok(speaker) => {
                self.inner = Some(speaker);
                self.notice = Some(match device {
                    Some(name) => format!("已切换输出设备：{name}"),
                    None => "已切换为默认输出设备".to_string(),
                });
                Ok(())
            }
            Err(err) => {
                self.inner = None;
                self.notice = Some(format!("{err}，已回退到无声模式"));
                Err(err)
            }
        }
    }

    /// 按当前目标设备名尝试重新连接声卡。
    pub fn try_reconnect(&mut self) -> Result<(), String> {
        let target = self.device.clone();
        self.switch_device(target.as_deref())
    }

    /// 返回当前选中的输出设备名；`None` 表示默认设备。
    pub fn current_device(&self) -> Option<&str> {
        self.device.as_deref()
    }

    /// 当前是否处于无声回退状态。
    pub fn is_silent(&self) -> bool {
        self.inner.is_none()
    }

    /// 取出一次性的状态提示消息（供宿主界面显示）。
    pub fn take_notice(&mut self) -> Option<String> {
        self.notice.take()
    }
}

impl Backend for FallbackSpeaker {
    fn play(&mut self, play: &Play) {
        let stream_err = self.inner.as_ref().and_then(Speaker::take_stream_error);
        if let Some(err) = stream_err {
            self.inner = None;
            self.notice = Some(format!("音频输出断开：{err}，已回退到无声模式"));
            return;
        }
        if let Some(speaker) = self.inner.as_mut() {
            speaker.play(play);
        }
    }

    fn take_notice(&mut self) -> Option<String> {
        FallbackSpeaker::take_notice(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_audio::{Channel, Sound};

    #[test]
    fn silent_mode_accepts_plays_without_panicking() {
        let mut backend = FallbackSpeaker::silent(None);
        assert!(backend.is_silent());
        assert_eq!(backend.current_device(), None);
        assert!(backend.take_notice().is_none());
        let play = Play {
            sound: Some(Sound::Click),
            id: "base:click".to_string(),
            key: "click".to_string(),
            channel: Channel::Ui,
            file: None,
            at: None,
            volume: 0.5,
            pitch: 1.0,
        };
        backend.play(&play);
        assert!(backend.is_silent());
    }
}
