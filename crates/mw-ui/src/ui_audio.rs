//! `Ui` 界面语义音效事件队列，以及与音频输出设备列表及切换提示有关的转发入口。

use crate::action::UiAction;
use crate::ui::{Screen, Ui};

/// 界面交互产生的语义音效事件（纯数据，不依赖音频后端）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UiSound {
    /// 主确认点击。
    Click,
    /// 返回、取消或关闭。
    Back,
    /// 切换页签。
    Tab,
    /// 开关切换，`true` 为开启、`false` 为关闭。
    Toggle(bool),
    /// 禁用或锁定操作反馈。
    Denied,
    /// 滑条刻度轻响。
    Tick,
}

fn action_sound(actions: &[UiAction]) -> Option<UiSound> {
    if actions
        .iter()
        .any(|a| matches!(a, UiAction::QuitToTitle | UiAction::ExitGame))
    {
        return Some(UiSound::Back);
    }
    if actions.iter().any(|a| {
        matches!(
            a,
            UiAction::Opened
                | UiAction::SaveGame
                | UiAction::ApplyTag(_)
                | UiAction::ApplyLists(_)
                | UiAction::ApplyForm(_)
                | UiAction::ApplyRoute(_)
                | UiAction::Dispose { .. }
                | UiAction::OrderOpen { .. }
                | UiAction::OrderJobs
                | UiAction::OrderPlan { .. }
                | UiAction::OrderKeep { .. }
                | UiAction::OrderStart { .. }
                | UiAction::OrderCancel { .. }
                | UiAction::PatternWrite(_)
        )
    }) {
        return Some(UiSound::Click);
    }
    if actions.iter().any(|a| matches!(a, UiAction::Closed)) {
        return Some(UiSound::Back);
    }
    None
}

impl Ui {
    /// 取出并清空待播放的界面音效事件队列。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    /// 压入一条待播放的界面音效事件。
    pub(crate) fn push_sound(&mut self, sound: UiSound) {
        self.sounds.push(sound);
    }

    /// 按单次事件返回的动作列表记录至多一条语义音效，避免确认与关闭在同一点击中双响。
    pub(crate) fn record_action_sounds(&mut self, actions: &[UiAction]) {
        if let Some(sound) = action_sound(actions) {
            self.push_sound(sound);
        }
    }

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

#[cfg(test)]
mod tests {
    use super::{action_sound, UiSound};
    use crate::action::UiAction;
    use crate::label_screen::TagChoice;
    use crate::list_screen::ListChoice;
    use crate::route_screen::RouteChoice;

    #[test]
    fn action_sound_maps_semantics_and_deduplicates_apply_plus_close() {
        assert_eq!(action_sound(&[UiAction::Opened]), Some(UiSound::Click));
        assert_eq!(action_sound(&[UiAction::Closed]), Some(UiSound::Back));
        assert_eq!(action_sound(&[UiAction::QuitToTitle]), Some(UiSound::Back));
        assert_eq!(action_sound(&[UiAction::ExitGame]), Some(UiSound::Back));
        assert_eq!(action_sound(&[UiAction::SaveGame]), Some(UiSound::Click));
        assert_eq!(
            action_sound(&[UiAction::Dispose { recover: false }]),
            Some(UiSound::Click)
        );
        assert_eq!(
            action_sound(&[UiAction::OrderOpen { item: 1 }]),
            Some(UiSound::Click)
        );
        assert_eq!(action_sound(&[UiAction::OrderJobs]), Some(UiSound::Click));
        assert_eq!(
            action_sound(&[UiAction::OrderCancel { id: 7 }]),
            Some(UiSound::Click)
        );
        assert_eq!(
            action_sound(&[UiAction::ApplyTag(TagChoice::default())]),
            Some(UiSound::Click)
        );
        assert_eq!(
            action_sound(&[
                UiAction::ApplyLists(ListChoice {
                    rows: Vec::new(),
                    rules: Vec::new(),
                    code: None,
                }),
                UiAction::Closed
            ]),
            Some(UiSound::Click)
        );
        assert_eq!(
            action_sound(&[UiAction::SaveGame, UiAction::QuitToTitle]),
            Some(UiSound::Back)
        );
        assert_eq!(
            action_sound(&[UiAction::ApplyRoute(RouteChoice { lines: Vec::new() })]),
            Some(UiSound::Click)
        );
        assert_eq!(action_sound(&[UiAction::LabBench]), None);
    }
}
