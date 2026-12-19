//! 暂停菜单和设置页。

mod nav;

use crate::action::UiAction;
use crate::draw::{Align, DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::keys_page::{is_left_press, KeysPage};
use crate::pad_binds_page::PadBindsPage;
use crate::settings::Settings;
use crate::settings_page::{Outcome, SettingsPage};
use crate::theme::*;
use crate::widgets::{button, draw_focus_ring, panel};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Main,
    Settings,
    Keys,
    PadBinds,
}

const MAIN_ITEMS: [&str; 5] = [
    "ui.menu.resume",
    "ui.menu.settings",
    "ui.menu.save",
    "ui.menu.quit_to_title",
    "ui.menu.exit",
];
const WIDTH: f32 = 320.0;
const ROW: f32 = 30.0;
const GAP: f32 = 8.0;

pub struct Menu {
    pub page: Page,
    pub settings: Settings,
    size: (f32, f32),
    pointer: (f32, f32),
    main_focus: Option<usize>,
    settings_page: SettingsPage,
    keys: KeysPage,
    pad_binds: PadBindsPage,
}

impl Menu {
    pub fn new(size: (f32, f32), settings: Settings) -> Self {
        Self::with_recipes(size, settings, false)
    }

    /// 创建暂停菜单并控制按键设置页是否展示全局配方查询键。
    pub fn with_recipes(size: (f32, f32), settings: Settings, show_recipes: bool) -> Self {
        Self {
            page: Page::Main,
            settings,
            size,
            pointer: (0.0, 0.0),
            main_focus: None,
            settings_page: SettingsPage::default(),
            keys: KeysPage {
                show_recipes,
                ..KeysPage::default()
            },
            pad_binds: PadBindsPage::default(),
        }
    }

    /// 窗口尺寸或界面缩放变化后重新布局，保留当前页和设置。
    pub fn set_size(&mut self, size: (f32, f32)) {
        self.size = size;
    }

    /// 更新设置页声音分页列出的输出设备名称列表。
    pub fn set_audio_devices(&mut self, devices: Vec<String>) {
        self.settings_page.set_audio_devices(devices);
    }

    /// 设置声音分页底部的输出设备切换或错误提示。
    pub fn set_audio_notice(&mut self, notice: Option<String>) {
        self.settings_page.set_audio_notice(notice);
    }

    fn column(&self, rows: usize) -> Rect {
        let h = rows as f32 * (ROW + GAP) + 44.0;
        Rect::new(
            ((self.size.0 - WIDTH) / 2.0).floor(),
            ((self.size.1 - h) / 2.0).floor(),
            WIDTH,
            h,
        )
    }

    fn row(&self, rows: usize, i: usize) -> Rect {
        let c = self.column(rows);
        Rect::new(
            c.x + PAD,
            c.y + 34.0 + i as f32 * (ROW + GAP),
            c.w - 2.0 * PAD,
            ROW,
        )
    }

    /// 设置页最后一行是“返回”。
    fn hit_row(&self, rows: usize) -> Option<usize> {
        (0..rows).find(|&i| self.row(rows, i).contains(self.pointer.0, self.pointer.1))
    }

    /// 按键页正在等新键。窗口层此时应把下一个物理键交给 `bind_key`，而不是当作游戏输入。
    pub fn listening(&self) -> bool {
        self.page == Page::Keys && self.keys.listening.is_some()
    }

    /// 手柄改键页正在等新手柄键。
    pub fn listening_pad(&self) -> bool {
        self.page == Page::PadBinds && self.pad_binds.listening.is_some()
    }

    /// 把物理键名（`KeyE` 这类）绑给正在等待的动作。
    pub fn bind_key(&mut self, key: &str) -> Vec<UiAction> {
        self.keys.bind(key, &mut self.settings)
    }

    /// 把通用手柄按键绑给手柄改键页中正在等待的动作。
    pub fn bind_pad(&mut self, button: crate::keybinds::gamepad::PadButton) -> Vec<UiAction> {
        self.pad_binds.bind(button, &mut self.settings)
    }

    fn settings_event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        match self
            .settings_page
            .event(self.size, self.pointer, ev, &mut self.settings)
        {
            Outcome::None => vec![],
            Outcome::Changed => vec![UiAction::SettingsChanged(self.settings.clone())],
            Outcome::Done => {
                self.page = Page::Main;
                vec![]
            }
            Outcome::OpenKeys => {
                self.page = Page::Keys;
                vec![]
            }
            Outcome::OpenPadBinds => {
                self.page = Page::PadBinds;
                vec![]
            }
        }
    }

    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        if self.page == Page::Keys {
            if let Some(actions) = self.keys_nav_event(ev) {
                return actions;
            }
        } else if self.page == Page::PadBinds {
            if let Some(actions) = self.pad_binds_nav_event(ev) {
                return actions;
            }
        }
        match (*ev, self.page) {
            (UiEvent::Move { x, y }, _) => {
                self.pointer = (x, y);
                self.main_focus = None;
                if self.page == Page::Settings {
                    return self.settings_event(ev);
                }
                vec![]
            }
            (UiEvent::Key(Key::Escape), Page::Main) => vec![UiAction::Closed],
            (UiEvent::Key(Key::Escape), Page::Settings) => {
                self.page = Page::Main;
                vec![]
            }
            (UiEvent::Key(Key::Escape), Page::Keys) => {
                if self.keys.listening.take().is_none() {
                    self.page = Page::Settings;
                }
                vec![]
            }
            (UiEvent::Key(Key::Escape), Page::PadBinds) => {
                if self.pad_binds.listening.take().is_none() {
                    self.page = Page::Settings;
                }
                vec![]
            }
            (UiEvent::Press { button, .. }, Page::Keys) if self.keys.listening.is_some() => {
                self.keys.mouse(button, &mut self.settings);
                vec![UiAction::SettingsChanged(self.settings.clone())]
            }
            (ev, Page::Keys) if is_left_press(&ev) => {
                match self.keys.click(self.size, self.pointer, &mut self.settings) {
                    Some(true) => self.page = Page::Settings,
                    Some(false) => {}
                    None => self.keys.listening = None,
                }
                vec![UiAction::SettingsChanged(self.settings.clone())]
            }
            (ev, Page::PadBinds) if is_left_press(&ev) => {
                match self
                    .pad_binds
                    .click(self.size, self.pointer, &mut self.settings)
                {
                    Some(true) => self.page = Page::Settings,
                    Some(false) => {}
                    None => self.pad_binds.cancel(),
                }
                vec![UiAction::SettingsChanged(self.settings.clone())]
            }
            (
                UiEvent::Release { .. }
                | UiEvent::Scroll(_)
                | UiEvent::Key(
                    Key::Up
                    | Key::Down
                    | Key::Left
                    | Key::Right
                    | Key::Enter
                    | Key::Tab
                    | Key::PrevPage
                    | Key::NextPage,
                ),
                Page::Settings,
            ) => self.settings_event(ev),
            (UiEvent::Press { .. }, Page::Settings) => self.settings_event(ev),
            (UiEvent::Key(Key::Up | Key::Down), Page::Main) => {
                let len = MAIN_ITEMS.len();
                let next = match (self.main_focus, *ev) {
                    (None, _) => 0,
                    (Some(i), UiEvent::Key(Key::Up)) => (i + len - 1) % len,
                    (Some(i), _) => (i + 1) % len,
                };
                self.main_focus = Some(next);
                vec![]
            }
            (UiEvent::Key(Key::Enter), Page::Main) => self.main_action(self.main_focus),
            (
                UiEvent::Press {
                    button: Button::Left,
                    ..
                },
                Page::Main,
            ) => self.main_action(self.hit_row(MAIN_ITEMS.len())),
            _ => vec![],
        }
    }

    fn main_action(&mut self, row: Option<usize>) -> Vec<UiAction> {
        match row {
            Some(0) => vec![UiAction::Closed],
            Some(1) => {
                self.page = Page::Settings;
                vec![]
            }
            Some(2) => vec![UiAction::SaveGame],
            Some(3) => vec![UiAction::QuitToTitle],
            Some(4) => vec![UiAction::ExitGame],
            _ => vec![],
        }
    }

    pub fn draw(&self, out: &mut DrawList) {
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        let (px, py) = self.pointer;
        match self.page {
            Page::Main => {
                panel(
                    out,
                    self.column(MAIN_ITEMS.len()),
                    &crate::i18n::tr("ui.menu.title"),
                );
                for (i, key) in MAIN_ITEMS.iter().enumerate() {
                    let r = self.row(MAIN_ITEMS.len(), i);
                    let active = r.contains(px, py) || self.main_focus == Some(i);
                    button(out, r, &crate::i18n::tr(key), active, true);
                    if self.main_focus == Some(i) {
                        draw_focus_ring(out, r);
                    }
                }
                let c = self.column(MAIN_ITEMS.len());
                out.text(
                    c.x + c.w / 2.0,
                    (c.bottom() + 8.0).min(self.size.1 - TEXT_SIZE - 4.0),
                    crate::keybinds::function_hint(&self.settings.keys),
                    TEXT_SIZE,
                    TEXT_DIM,
                    Align::Center,
                );
            }
            Page::Settings => self
                .settings_page
                .draw(self.size, self.pointer, &self.settings, out),
            Page::Keys => self.keys.draw(self.size, self.pointer, &self.settings, out),
            Page::PadBinds => self
                .pad_binds
                .draw(self.size, self.pointer, &self.settings, out),
        }
    }
}
