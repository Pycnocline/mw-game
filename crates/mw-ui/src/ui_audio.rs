//! `Ui` 上与音频输出设备列表及切换提示有关的转发入口。

use crate::ui::{Screen, Ui};

impl Ui {
    /// 更新可用音频输出设备列表，并同步到当前打开的暂停菜单。
    pub fn set_audio_devices(&mut self, devices: Vec<String>) {
        self.audio_devices = devices.clone();
        if let Screen::Menu(m) = &mut self.screen {
            m.set_audio_devices(devices);
        }
    }

    /// 更新声音设置页的设备切换或错误提示，并同步到当前打开的暂停菜单。
    pub fn set_audio_notice(&mut self, notice: Option<String>) {
        self.audio_notice = notice.clone();
        if let Screen::Menu(m) = &mut self.screen {
            m.set_audio_notice(notice);
        }
    }
}
