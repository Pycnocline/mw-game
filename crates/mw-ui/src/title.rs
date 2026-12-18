//! 标题主菜单：新建世界、继续游戏、设置、退出。
//!
//! 与暂停菜单一样只产出动作，不碰世界和存档；是否有存档由调用方告知。

use crate::draw::{Align, DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::menu::{Menu, Page};
use crate::settings::Settings;
use crate::theme::*;
use crate::widgets::button;

/// 标题菜单交给游戏处理的结果。
#[derive(Clone, Debug, PartialEq)]
pub enum TitleAction {
    NewWorld,
    /// 载入最近一次游玩的世界。
    Continue,
    /// 设置改动，随时生效。
    SettingsChanged(Settings),
    /// 离开设置页，调用方应把设置落盘。
    SettingsDone(Settings),
    Exit,
}

const ITEMS: [&str; 4] = ["新建世界", "继续游戏", "设置", "退出游戏"];
const WIDTH: f32 = 260.0;
const ROW: f32 = 34.0;
const GAP: f32 = 10.0;

pub struct Title {
    menu: Menu,
    in_settings: bool,
    has_save: bool,
    size: (f32, f32),
    pointer: (f32, f32),
}

impl Title {
    pub fn new(size: (f32, f32), settings: Settings, has_save: bool) -> Self {
        let mut menu = Menu::new(size, settings);
        menu.page = Page::Settings;
        Self {
            menu,
            in_settings: false,
            has_save,
            size,
            pointer: (0.0, 0.0),
        }
    }

    pub fn set_size(&mut self, size: (f32, f32)) {
        self.size = size;
        self.menu.set_size(size);
    }

    pub fn settings(&self) -> &Settings {
        &self.menu.settings
    }

    fn row(&self, i: usize) -> Rect {
        let top = (self.size.1 * 0.42).floor();
        Rect::new(
            ((self.size.0 - WIDTH) / 2.0).floor(),
            top + i as f32 * (ROW + GAP),
            WIDTH,
            ROW,
        )
    }

    fn enabled(&self, i: usize) -> bool {
        i != 1 || self.has_save
    }

    fn hit(&self) -> Option<usize> {
        (0..ITEMS.len()).find(|&i| self.row(i).contains(self.pointer.0, self.pointer.1))
    }

    pub fn event(&mut self, ev: &UiEvent) -> Vec<TitleAction> {
        if self.in_settings {
            let mut out = Vec::new();
            let changed = (self.menu.event(ev).iter())
                .any(|a| matches!(a, crate::UiAction::SettingsChanged(_)));
            if changed {
                out.push(TitleAction::SettingsChanged(self.menu.settings.clone()));
            }
            // 设置页的“返回”和 Esc 会把页面切回暂停菜单主页：此时回到标题。
            if self.menu.page == Page::Main {
                self.menu.page = Page::Settings;
                self.in_settings = false;
                out.push(TitleAction::SettingsDone(self.menu.settings.clone()));
            }
            return out;
        }
        match *ev {
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                vec![]
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => match self.hit().filter(|&i| self.enabled(i)) {
                Some(0) => vec![TitleAction::NewWorld],
                Some(1) => vec![TitleAction::Continue],
                Some(2) => {
                    self.in_settings = true;
                    vec![]
                }
                Some(3) => vec![TitleAction::Exit],
                _ => vec![],
            },
            UiEvent::Key(Key::Enter) if self.has_save => vec![TitleAction::Continue],
            UiEvent::Key(Key::Enter) => vec![TitleAction::NewWorld],
            _ => vec![],
        }
    }

    pub fn draw(&self, out: &mut DrawList) {
        if self.in_settings {
            self.menu.draw(out);
            return;
        }
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        let mid = self.size.0 / 2.0;
        let top = (self.size.1 * 0.42).floor();
        out.text(mid, top - 92.0, "mw-game", 44.0, ACCENT, Align::Center);
        out.text(
            mid,
            top - 34.0,
            "体素工业沙盒",
            TITLE_SIZE,
            TEXT_DIM,
            Align::Center,
        );
        for (i, label) in ITEMS.iter().enumerate() {
            let r = self.row(i);
            button(
                out,
                r,
                label,
                r.contains(self.pointer.0, self.pointer.1),
                self.enabled(i),
            );
        }
    }
}
