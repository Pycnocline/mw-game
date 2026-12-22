//! 联机登录页：服务器地址、账号、密码与可选邀请码。记住过的账号可留空密码直接进入。
//! “高级设置”里可以指定协议，按服务器记住。

use super::action::{ConnectMode, TitleAction};
use super::Title;
use crate::draw::{Align, DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::theme::*;
use crate::widgets::{button, panel};

/// 各栏的字符上限：地址、账号、密码、邀请码。
const LIMITS: [usize; 4] = [64, 16, 64, 32];
const ADDR: usize = 0;
const NAME: usize = 1;
const PASSWORD: usize = 2;
const INVITE: usize = 3;
const LABELS: [&str; 4] = [
    "ui.title.connect_addr",
    "ui.title.connect_name",
    "ui.title.connect_password",
    "ui.title.connect_invite",
];
const HINTS: [&str; 4] = [
    "ui.title.connect_addr_hint",
    "ui.title.connect_name_hint",
    "ui.title.connect_password_hint",
    "ui.title.connect_invite_hint",
];

impl Title {
    /// 预填上次进过的服务器和账号；这台电脑记着它的登录时，密码留空即可进入。
    pub fn with_login(mut self, addr: &str, name: &str) -> Self {
        self.connect.remember(addr, name);
        self
    }

    /// 各个记住过的服务器上次用的协议；填到这个地址时沿用。
    pub fn with_server_modes(mut self, modes: Vec<(String, ConnectMode)>) -> Self {
        self.connect.modes = modes;
        self
    }
}

pub(super) struct ConnectPage {
    fields: [String; 4],
    remembered: Option<(String, String)>,
    pub(super) modes: Vec<(String, ConnectMode)>,
    /// 这次手动选的协议；没选过就按服务器记住的。
    chosen: Option<ConnectMode>,
    advanced: bool,
    focus: usize,
    pub(super) error_key: Option<&'static str>,
    size: (f32, f32),
    pointer: (f32, f32),
}

impl ConnectPage {
    pub(super) fn new(size: (f32, f32)) -> Self {
        Self {
            fields: Default::default(),
            remembered: None,
            modes: Vec::new(),
            chosen: None,
            advanced: false,
            focus: ADDR,
            error_key: None,
            size,
            pointer: (0.0, 0.0),
        }
    }

    pub(super) fn set_size(&mut self, size: (f32, f32)) {
        self.size = size;
    }

    pub(super) fn remember(&mut self, addr: &str, name: &str) {
        self.fields[ADDR] = addr.to_owned();
        self.fields[NAME] = name.to_owned();
        self.remembered = Some((addr.to_owned(), name.to_owned()));
    }

    pub(super) fn reset(&mut self) {
        self.fields[PASSWORD].clear();
        self.error_key = None;
        self.chosen = None;
        self.focus = if self.fields[ADDR].is_empty() {
            ADDR
        } else if self.fields[NAME].is_empty() {
            NAME
        } else {
            PASSWORD
        };
    }

    /// 当前填的正是记住登录的那个账号。
    fn is_remembered(&self) -> bool {
        self.remembered.as_ref().is_some_and(|(addr, name)| {
            addr == self.fields[ADDR].trim() && name == self.fields[NAME].trim()
        })
    }

    /// 当前会用的协议。
    fn mode(&self) -> ConnectMode {
        let addr = self.fields[ADDR].trim();
        let saved = self.modes.iter().find(|(a, _)| a == addr);
        self.chosen.or(saved.map(|(_, m)| *m)).unwrap_or_default()
    }

    /// 协议不是默认值时一直显示，免得看不见自己在用什么。
    fn shows_mode(&self) -> bool {
        self.advanced || self.mode() != ConnectMode::Auto
    }

    /// “高级设置”开关和它右边的协议按钮。
    pub(super) fn advanced_buttons(&self) -> [Rect; 2] {
        let p = self.panel_rect();
        let y = p.y + 260.0;
        let toggle = Rect::new(p.x + PAD, y, 112.0, 26.0);
        let mode = Rect::new(toggle.right() + 8.0, y, 200.0, 26.0);
        [toggle, mode]
    }

    fn panel_rect(&self) -> Rect {
        let w = (self.size.0 - 40.0).clamp(380.0, 540.0);
        let h = 376.0;
        Rect::new(
            ((self.size.0 - w) / 2.0).floor().max(0.0),
            ((self.size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        )
    }

    pub(super) fn field_rect(&self, idx: usize) -> Rect {
        let p = self.panel_rect();
        Rect::new(
            p.x + PAD,
            p.y + 54.0 + idx as f32 * 56.0,
            p.w - 2.0 * PAD,
            26.0,
        )
    }

    /// 登录、注册、返回。
    pub(super) fn buttons(&self) -> [Rect; 3] {
        let p = self.panel_rect();
        let y = p.bottom() - PAD - 28.0;
        let back = Rect::new(p.right() - PAD - 88.0, y, 88.0, 28.0);
        let register = Rect::new(back.x - 112.0, y, 104.0, 28.0);
        let login = Rect::new(register.x - 112.0, y, 104.0, 28.0);
        [login, register, back]
    }

    fn push_char(&mut self, c: char) {
        if c.is_control() {
            return;
        }
        let buf = &mut self.fields[self.focus];
        if buf.chars().count() < LIMITS[self.focus] {
            buf.push(c);
            self.error_key = None;
        }
    }

    fn submit(&mut self, register: bool) -> Vec<TitleAction> {
        let addr = self.fields[ADDR].trim().to_owned();
        let name = self.fields[NAME].trim().to_owned();
        let password = self.fields[PASSWORD].clone();
        let missing = if addr.is_empty() {
            Some((ADDR, "ui.title.connect_err_addr"))
        } else if name.is_empty() {
            Some((NAME, "ui.title.connect_err_name"))
        } else if password.is_empty() && (register || !self.is_remembered()) {
            Some((PASSWORD, "ui.title.connect_err_password"))
        } else {
            None
        };
        if let Some((field, key)) = missing {
            self.focus = field;
            self.error_key = Some(key);
            return vec![];
        }
        self.error_key = None;
        vec![TitleAction::ConnectServer {
            addr,
            name,
            password,
            invite: self.fields[INVITE].trim().to_owned(),
            register,
            mode: self.mode(),
        }]
    }

    pub(super) fn event(&mut self, ev: &UiEvent) -> (Vec<TitleAction>, bool) {
        match *ev {
            UiEvent::Move { x, y } => self.pointer = (x, y),
            UiEvent::Key(Key::Escape) => return (vec![], true),
            UiEvent::Key(Key::Tab) => self.focus = (self.focus + 1) % self.fields.len(),
            UiEvent::Key(Key::Enter) => return (self.submit(false), false),
            UiEvent::Key(Key::Backspace) => {
                self.fields[self.focus].pop();
                self.error_key = None;
            }
            UiEvent::Char(c) => self.push_char(c),
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                let (x, y) = self.pointer;
                let [login, register, back] = self.buttons();
                let [toggle, mode] = self.advanced_buttons();
                if toggle.contains(x, y) {
                    self.advanced = !self.advanced;
                } else if self.shows_mode() && mode.contains(x, y) {
                    self.chosen = Some(self.mode().next());
                    self.error_key = None;
                } else if let Some(i) = (0..4).find(|&i| self.field_rect(i).contains(x, y)) {
                    self.focus = i;
                } else if login.contains(x, y) {
                    return (self.submit(false), false);
                } else if register.contains(x, y) {
                    return (self.submit(true), false);
                } else if back.contains(x, y) {
                    return (vec![], true);
                }
            }
            _ => {}
        }
        (vec![], false)
    }

    pub(super) fn draw(&self, out: &mut DrawList) {
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        let p = self.panel_rect();
        panel(out, p, &crate::i18n::tr("ui.title.connect_title"));
        for (i, value) in self.fields.iter().enumerate() {
            let r = self.field_rect(i);
            let active = self.focus == i;
            out.text(
                p.x + PAD,
                r.y - 17.0,
                crate::i18n::tr(LABELS[i]),
                TEXT_SIZE,
                TEXT_DIM,
                Align::Left,
            );
            out.fill(r, SLOT);
            out.frame(r, if active { ACCENT } else { ACCENT_DIM }, 1.0);
            let value = if i == PASSWORD {
                "*".repeat(value.chars().count())
            } else {
                value.clone()
            };
            let (text, color) = if !value.is_empty() {
                (value + if active { "_" } else { "" }, TEXT)
            } else if i == PASSWORD && self.is_remembered() {
                (crate::i18n::tr("ui.title.connect_remembered"), TEXT_DIM)
            } else if active {
                ("_".to_owned(), TEXT)
            } else {
                (crate::i18n::tr(HINTS[i]), TEXT_DIM)
            };
            out.text(r.x + 6.0, r.y + 6.0, text, TEXT_SIZE, color, Align::Left);
        }
        let [toggle, mode] = self.advanced_buttons();
        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        let text = crate::i18n::tr("ui.title.connect_advanced");
        button(out, toggle, &text, hover(toggle), true);
        if self.shows_mode() {
            let text = crate::i18n::tr(self.mode().label_key());
            button(out, mode, &text, hover(mode), true);
        }
        let buttons = self.buttons();
        if let Some(key) = self.error_key {
            let y = buttons[0].y - 20.0;
            let text = crate::i18n::tr(key);
            out.text(p.x + PAD, y, text, TEXT_SIZE, WARN, Align::Left);
        }
        let labels = [
            "ui.title.connect_btn",
            "ui.title.connect_register",
            "ui.manage.back",
        ];
        for (rect, key) in buttons.into_iter().zip(labels) {
            let hover = rect.contains(self.pointer.0, self.pointer.1);
            button(out, rect, &crate::i18n::tr(key), hover, true);
        }
    }
}
