//! 汇总各子界面、常驻查询栏与生产流程图的 `UiSound` 队列到 `Ui::sounds`，并与动作兜底音效去重。

use crate::action::UiAction;
use crate::ui::{Screen, Ui};
use crate::ui_audio::UiSound;

impl Ui {
    /// 从当前打开的子界面取出待播放音效（须在 `Screen` 被替换为 `Hud` 之前调用）。
    pub(crate) fn take_screen_sounds(&mut self) -> Vec<UiSound> {
        match &mut self.screen {
            Screen::Hud | Screen::External => Vec::new(),
            Screen::Inventory(s) => s.take_sounds(),
            Screen::Creative(s) => s.take_sounds(),
            Screen::Machine(s) => s.take_sounds(),
            Screen::Recipes(s) => s.take_sounds(),
            Screen::Label(s) => s.take_sounds(),
            Screen::List(s) => s.take_sounds(),
            Screen::Form(s) => s.take_sounds(),
            Screen::Route(s) => s.take_sounds(),
            Screen::Frequency(s) => s.take_sounds(),
            Screen::Tank(s) => s.take_sounds(),
            Screen::Site(s) => s.take_sounds(),
            Screen::Disposal(s) => s.take_sounds(),
            Screen::Casting(s) => s.take_sounds(),
            Screen::Vault(s) => s.take_sounds(),
            Screen::Drive(s) => s.take_sounds(),
            Screen::Cabinet(s) => s.take_sounds(),
            Screen::Pattern(s) => s.take_sounds(),
            Screen::Providers(s) => s.take_sounds(),
            Screen::Order(s) => s.take_sounds(),
            Screen::Menu(s) => s.take_sounds(),
            Screen::Quick(s) => s.take_sounds(),
        }
    }

    /// 合并单次事件产生的子界面音效；仅当子界面未发声时才使用动作列表兜底映射，避免双响。
    pub(crate) fn record_event_sounds(&mut self, child_sounds: Vec<UiSound>, actions: &[UiAction]) {
        if child_sounds.is_empty() {
            self.record_action_sounds(actions);
        } else {
            self.sounds.extend(child_sounds);
        }
    }

    /// 排空查询栏（含内部配方窗口）及当前子界面的待播放音效，并与动作兜底去重。
    pub(crate) fn drain_dock_sounds(&mut self, actions: &[UiAction]) {
        let mut sounds = self.dock.take_sounds();
        sounds.extend(self.take_screen_sounds());
        self.record_event_sounds(sounds, actions);
    }
}
