//! 暂停菜单和设置页。

use crate::action::UiAction;
use crate::draw::{Align, DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::keys_page::{is_left_press, KeysPage};
use crate::settings::{Settings, FIELDS};
use crate::theme::*;
use crate::widgets::{bar, button, panel};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Main,
    Settings,
    Keys,
}

const MAIN_ITEMS: [&str; 5] = ["继续游戏", "设置", "保存游戏", "返回标题", "退出游戏"];
const WIDTH: f32 = 320.0;
const ROW: f32 = 30.0;
const GAP: f32 = 8.0;
const SLIDER_W: f32 = 130.0;

pub struct Menu {
    pub page: Page,
    pub settings: Settings,
    size: (f32, f32),
    pointer: (f32, f32),
    dragging: Option<usize>,
    keys: KeysPage,
}

impl Menu {
    pub fn new(size: (f32, f32), settings: Settings) -> Self {
        Self {
            page: Page::Main,
            settings,
            size,
            pointer: (0.0, 0.0),
            dragging: None,
            keys: KeysPage::default(),
        }
    }

    /// 窗口尺寸或界面缩放变化后重新布局，保留当前页和设置。
    pub fn set_size(&mut self, size: (f32, f32)) {
        self.size = size;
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

    fn slider(&self, i: usize) -> Rect {
        let r = self.row(FIELDS.len() + 2, i);
        Rect::new(r.right() - SLIDER_W - 70.0, r.y + 11.0, SLIDER_W, 8.0)
    }

    /// 设置页最后一行是“返回”。
    fn hit_row(&self, rows: usize) -> Option<usize> {
        (0..rows).find(|&i| self.row(rows, i).contains(self.pointer.0, self.pointer.1))
    }

    fn apply_drag(&mut self, i: usize) {
        let (f, _) = FIELDS[i];
        if !Settings::is_toggle(f) {
            let r = self.slider(i);
            self.settings.set_fraction(f, (self.pointer.0 - r.x) / r.w);
        }
    }

    /// 按键页正在等新键。窗口层此时应把下一个物理键交给 `bind_key`，而不是当作游戏输入。
    pub fn listening(&self) -> bool {
        self.page == Page::Keys && self.keys.listening.is_some()
    }

    /// 把物理键名（`KeyE` 这类）绑给正在等待的动作。
    pub fn bind_key(&mut self, key: &str) -> Vec<UiAction> {
        self.keys.bind(key, &mut self.settings)
    }

    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        match (*ev, self.page) {
            (UiEvent::Move { x, y }, _) => {
                self.pointer = (x, y);
                if let Some(i) = self.dragging {
                    self.apply_drag(i);
                    return vec![UiAction::SettingsChanged(self.settings.clone())];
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
            (UiEvent::Release { .. }, _) => {
                self.dragging = None;
                vec![]
            }
            (
                UiEvent::Press {
                    button: Button::Left,
                    ..
                },
                Page::Main,
            ) => match self.hit_row(MAIN_ITEMS.len()) {
                Some(0) => vec![UiAction::Closed],
                Some(1) => {
                    self.page = Page::Settings;
                    vec![]
                }
                Some(2) => vec![UiAction::SaveGame],
                Some(3) => vec![UiAction::QuitToTitle],
                Some(4) => vec![UiAction::ExitGame],
                _ => vec![],
            },
            (
                UiEvent::Press {
                    button: Button::Left,
                    ..
                },
                Page::Settings,
            ) => match self.hit_row(FIELDS.len() + 2) {
                Some(i) if i == FIELDS.len() => {
                    self.page = Page::Keys;
                    vec![]
                }
                Some(i) if i == FIELDS.len() + 1 => {
                    self.page = Page::Main;
                    vec![]
                }
                Some(i) => {
                    let (f, _) = FIELDS[i];
                    if Settings::is_toggle(f) {
                        self.settings.toggle(f);
                    } else {
                        self.dragging = Some(i);
                        self.apply_drag(i);
                    }
                    vec![UiAction::SettingsChanged(self.settings.clone())]
                }
                None => vec![],
            },
            _ => vec![],
        }
    }

    pub fn draw(&self, out: &mut DrawList) {
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        let (px, py) = self.pointer;
        match self.page {
            Page::Main => {
                panel(out, self.column(MAIN_ITEMS.len()), "暂停");
                for (i, label) in MAIN_ITEMS.iter().enumerate() {
                    let r = self.row(MAIN_ITEMS.len(), i);
                    button(out, r, label, r.contains(px, py), true);
                }
                let c = self.column(MAIN_ITEMS.len());
                out.text(
                    c.x + c.w / 2.0,
                    c.bottom() + 8.0,
                    crate::keybinds::function_hint(&self.settings.keys),
                    TEXT_SIZE,
                    TEXT_DIM,
                    Align::Center,
                );
            }
            Page::Settings => {
                let rows = FIELDS.len() + 2;
                panel(out, self.column(rows), "设置");
                for (i, (f, label)) in FIELDS.iter().enumerate() {
                    let r = self.row(rows, i);
                    if r.contains(px, py) {
                        out.fill(r, SLOT_HOVER);
                    }
                    out.text(
                        r.x + 6.0,
                        r.y + 8.0,
                        *label,
                        TEXT_SIZE + 1.0,
                        TEXT,
                        Align::Left,
                    );
                    if !Settings::is_toggle(*f) {
                        bar(out, self.slider(i), self.settings.fraction(*f), ACCENT_DIM);
                    }
                    out.text(
                        r.right() - 6.0,
                        r.y + 8.0,
                        self.settings.value_text(*f),
                        TEXT_SIZE + 1.0,
                        ACCENT,
                        Align::Right,
                    );
                }
                let keys = self.row(rows, FIELDS.len());
                button(out, keys, "按键设置…", keys.contains(px, py), true);
                let back = self.row(rows, FIELDS.len() + 1);
                button(out, back, "返回", back.contains(px, py), true);
            }
            Page::Keys => self.keys.draw(self.size, self.pointer, &self.settings, out),
        }
    }
}
