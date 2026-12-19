//! 多人联机连接页：填写服务端地址、证书指纹或域名、掩码票据（十六进制或路径）与传输模式。

use super::action::{ConnectMode, TitleAction};
use crate::draw::{Align, DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::theme::*;
use crate::widgets::{button, panel};

const MAX_ADDR_CHARS: usize = 64;
const MAX_TRUST_CHARS: usize = 128;
const MAX_TICKET_CHARS: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Addr,
    Trust,
    Ticket,
}

impl Field {
    fn next(self) -> Self {
        match self {
            Self::Addr => Self::Trust,
            Self::Trust => Self::Ticket,
            Self::Ticket => Self::Addr,
        }
    }
}

pub(super) struct ConnectPage {
    addr: String,
    trust: String,
    ticket: String,
    pub(super) mode: ConnectMode,
    focus: Field,
    pub(super) error_key: Option<&'static str>,
    size: (f32, f32),
    pointer: (f32, f32),
}

impl ConnectPage {
    pub(super) fn new(size: (f32, f32)) -> Self {
        Self {
            addr: String::new(),
            trust: String::new(),
            ticket: String::new(),
            mode: ConnectMode::Auto,
            focus: Field::Addr,
            error_key: None,
            size,
            pointer: (0.0, 0.0),
        }
    }

    pub(super) fn set_size(&mut self, size: (f32, f32)) {
        self.size = size;
    }

    pub(super) fn reset(&mut self) {
        self.ticket.clear();
        self.error_key = None;
        self.focus = Field::Addr;
    }

    fn panel_rect(&self) -> Rect {
        let w = (self.size.0 - 40.0).clamp(380.0, 540.0);
        let h = 340.0;
        Rect::new(
            ((self.size.0 - w) / 2.0).floor().max(0.0),
            ((self.size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        )
    }

    fn field_rect(&self, idx: usize) -> Rect {
        let p = self.panel_rect();
        Rect::new(
            p.x + PAD,
            p.y + 62.0 + idx as f32 * 64.0,
            p.w - 2.0 * PAD,
            28.0,
        )
    }

    pub(super) fn mode_rect(&self) -> Rect {
        let p = self.panel_rect();
        Rect::new(p.x + PAD, p.y + 244.0, 180.0, 28.0)
    }

    fn buttons(&self) -> (Rect, Rect) {
        let p = self.panel_rect();
        let y = p.bottom() - PAD - 28.0;
        let back = Rect::new(p.right() - PAD - 88.0, y, 88.0, 28.0);
        let connect = Rect::new(back.x - 112.0, y, 104.0, 28.0);
        (connect, back)
    }

    fn push_char(&mut self, c: char) {
        if c.is_control() {
            return;
        }
        let (buf, limit) = match self.focus {
            Field::Addr => (&mut self.addr, MAX_ADDR_CHARS),
            Field::Trust => (&mut self.trust, MAX_TRUST_CHARS),
            Field::Ticket => (&mut self.ticket, MAX_TICKET_CHARS),
        };
        if buf.chars().count() < limit {
            buf.push(c);
            self.error_key = None;
        }
    }

    fn pop_char(&mut self) {
        match self.focus {
            Field::Addr => {
                self.addr.pop();
            }
            Field::Trust => {
                self.trust.pop();
            }
            Field::Ticket => {
                self.ticket.pop();
            }
        }
        self.error_key = None;
    }

    fn submit(&mut self) -> Vec<TitleAction> {
        let addr = self.addr.trim().to_owned();
        let trust = self.trust.trim().to_owned();
        let ticket = self.ticket.trim().to_owned();
        if addr.is_empty() {
            self.error_key = Some("ui.title.connect_err_addr");
            self.focus = Field::Addr;
            return vec![];
        }
        if trust.is_empty() {
            self.error_key = Some("ui.title.connect_err_trust");
            self.focus = Field::Trust;
            return vec![];
        }
        if ticket.is_empty() {
            self.error_key = Some("ui.title.connect_err_ticket");
            self.focus = Field::Ticket;
            return vec![];
        }
        self.error_key = None;
        vec![TitleAction::ConnectServer {
            addr,
            trust,
            ticket,
            mode: self.mode,
        }]
    }

    pub(super) fn event(&mut self, ev: &UiEvent) -> (Vec<TitleAction>, bool) {
        match *ev {
            UiEvent::Move { x, y } => self.pointer = (x, y),
            UiEvent::Key(Key::Escape) => return (vec![], true),
            UiEvent::Key(Key::Tab) => self.focus = self.focus.next(),
            UiEvent::Key(Key::Enter) => return (self.submit(), false),
            UiEvent::Key(Key::Backspace) => self.pop_char(),
            UiEvent::Char(c) => self.push_char(c),
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                let (x, y) = self.pointer;
                if self.field_rect(0).contains(x, y) {
                    self.focus = Field::Addr;
                } else if self.field_rect(1).contains(x, y) {
                    self.focus = Field::Trust;
                } else if self.field_rect(2).contains(x, y) {
                    self.focus = Field::Ticket;
                } else if self.mode_rect().contains(x, y) {
                    self.mode = self.mode.next();
                } else {
                    let (connect, back) = self.buttons();
                    if connect.contains(x, y) {
                        return (self.submit(), false);
                    }
                    if back.contains(x, y) {
                        return (vec![], true);
                    }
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
        let masked_ticket: String = "*".repeat(self.ticket.chars().count());
        let rows = [
            (
                Field::Addr,
                "ui.title.connect_addr",
                "ui.title.connect_addr_hint",
                self.addr.as_str(),
            ),
            (
                Field::Trust,
                "ui.title.connect_trust",
                "ui.title.connect_trust_hint",
                self.trust.as_str(),
            ),
            (
                Field::Ticket,
                "ui.title.connect_ticket",
                "ui.title.connect_ticket_hint",
                masked_ticket.as_str(),
            ),
        ];
        for (i, (field, label_key, hint_key, val)) in rows.iter().enumerate() {
            let r = self.field_rect(i);
            let active = self.focus == *field;
            out.text(
                p.x + PAD,
                r.y - 18.0,
                crate::i18n::tr(label_key),
                TEXT_SIZE,
                TEXT_DIM,
                Align::Left,
            );
            out.fill(r, SLOT);
            out.frame(r, if active { ACCENT } else { ACCENT_DIM }, 1.0);
            let shown = if val.is_empty() && !active {
                (crate::i18n::tr(hint_key), TEXT_DIM)
            } else if active {
                (format!("{val}_"), TEXT)
            } else {
                ((*val).to_owned(), TEXT)
            };
            out.text(
                r.x + 6.0,
                r.y + 7.0,
                shown.0,
                TEXT_SIZE,
                shown.1,
                Align::Left,
            );
        }
        let mr = self.mode_rect();
        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        let mode_label = format!(
            "{}: {}",
            crate::i18n::tr("ui.title.connect_mode"),
            crate::i18n::tr(self.mode.label_key())
        );
        button(out, mr, &mode_label, hover(mr), true);
        if let Some(key) = self.error_key {
            out.text(
                mr.right() + 12.0,
                mr.y + 7.0,
                crate::i18n::tr(key),
                TEXT_SIZE,
                WARN,
                Align::Left,
            );
        }
        let (connect, back) = self.buttons();
        button(
            out,
            connect,
            &crate::i18n::tr("ui.title.connect_btn"),
            hover(connect),
            true,
        );
        button(
            out,
            back,
            &crate::i18n::tr("ui.manage.back"),
            hover(back),
            true,
        );
    }
}
