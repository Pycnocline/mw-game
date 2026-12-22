//! 暂停菜单和设置页。

mod keys;
mod lab;
mod nav;

use crate::action::UiAction;
use crate::draw::{Align, DrawList, Rect};
use crate::input::{is_left_press, Button, Key, UiEvent};
use crate::keys_page::KeysPage;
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
    Lab,
}

pub use lab::LabRow;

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
    /// 实验项；为空时主菜单没有实验功能入口。
    pub lab: Vec<LabRow>,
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
            lab: Vec::new(),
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

    /// 主菜单各行的文字键。
    fn main_items(&self) -> Vec<&'static str> {
        let mut items = MAIN_ITEMS.to_vec();
        if !self.lab.is_empty() {
            items.insert(2, "ui.menu.lab");
        }
        items
    }

    fn open_page(&mut self, page: Page) {
        self.page = page;
        self.main_focus = None;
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

    /// 手柄改键页正在等新手柄键。
    pub fn listening_pad(&self) -> bool {
        self.page == Page::PadBinds && self.pad_binds.listening.is_some()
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
            Outcome::Changed => vec![UiAction::SettingsChanged(Box::new(self.settings.clone()))],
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
            return self.keys_event(ev);
        } else if self.page == Page::PadBinds {
            if let Some(actions) = self.pad_binds_nav_event(ev) {
                return actions;
            }
        } else if self.page == Page::Lab {
            return self.lab_event(ev);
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
            (UiEvent::Key(Key::Escape), Page::PadBinds) => {
                if self.pad_binds.listening.take().is_none() {
                    self.page = Page::Settings;
                }
                vec![]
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
                vec![UiAction::SettingsChanged(Box::new(self.settings.clone()))]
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
                let len = self.main_items().len();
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
            ) => self.main_action(self.hit_row(self.main_items().len())),
            _ => vec![],
        }
    }

    fn main_action(&mut self, row: Option<usize>) -> Vec<UiAction> {
        let key = row.and_then(|i| self.main_items().get(i).copied());
        match key {
            Some("ui.menu.resume") => vec![UiAction::Closed],
            Some("ui.menu.settings") => {
                self.page = Page::Settings;
                vec![]
            }
            Some("ui.menu.lab") => {
                self.open_page(Page::Lab);
                vec![]
            }
            Some("ui.menu.save") => vec![UiAction::SaveGame],
            Some("ui.menu.quit_to_title") => vec![UiAction::QuitToTitle],
            Some("ui.menu.exit") => vec![UiAction::ExitGame],
            _ => vec![],
        }
    }

    pub fn draw(&self, out: &mut DrawList) {
        out.look = self.settings.look();
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        let (px, py) = self.pointer;
        match self.page {
            Page::Main => {
                let items = self.main_items();
                panel(
                    out,
                    self.column(items.len()),
                    &crate::i18n::tr("ui.menu.title"),
                );
                for (i, key) in items.iter().enumerate() {
                    let r = self.row(items.len(), i);
                    let active = r.contains(px, py) || self.main_focus == Some(i);
                    button(out, r, &crate::i18n::tr(key), active, true);
                    if self.main_focus == Some(i) {
                        draw_focus_ring(out, r);
                    }
                }
                let c = self.column(items.len());
                // 压在深色遮罩上，不随外观换色。
                out.plain_text(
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
            Page::Lab => self.draw_lab(out),
        }
    }
}
