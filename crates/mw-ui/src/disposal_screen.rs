//! 只允许明确点击的破坏性操作。按回车不提交。
use crate::action::UiAction;
use crate::draw::{Align, DrawList, Rect};
use crate::i18n::{tr, tr_args};
use crate::input::{Button, Key, UiEvent};
use crate::theme::*;
use crate::widgets::{button, panel};

pub struct Screen {
    size: (f32, f32),
    rect: Rect,
    pointer: (f32, f32),
    held: Option<String>,
    stacks: u8,
}

impl Screen {
    pub fn new(size: (f32, f32), held: Option<String>, stacks: u8) -> Self {
        let w = 392.0;
        let h = 162.0;
        Self {
            size,
            rect: Rect::new(
                ((size.0 - w) / 2.).max(0.),
                ((size.1 - h) / 2.).max(0.),
                w,
                h,
            ),
            pointer: (-1., -1.),
            held,
            stacks,
        }
    }

    fn controls(&self) -> [(Rect, bool, &'static str); 3] {
        let x = self.rect.x + PAD;
        let w = self.rect.w - 2. * PAD;
        let y = self.rect.y + 86.;
        [
            (
                Rect::new(x, y, w / 2. - 3., 26.),
                self.held.is_some(),
                "ui.disposal.confirm",
            ),
            (
                Rect::new(x + w / 2. + 3., y, w / 2. - 3., 26.),
                self.stacks > 0,
                "ui.disposal.recover",
            ),
            (Rect::new(x, y + 32., w, 26.), true, "ui.label.close"),
        ]
    }

    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        match *ev {
            UiEvent::Key(Key::Escape) => return vec![UiAction::Closed],
            UiEvent::Move { x, y } => self.pointer = (x, y),
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                for (i, (rect, active, _)) in self.controls().iter().enumerate() {
                    if *active && rect.contains(self.pointer.0, self.pointer.1) {
                        if i == 2 {
                            return vec![UiAction::Closed];
                        }
                        return vec![UiAction::Dispose { recover: i == 1 }, UiAction::Closed];
                    }
                }
            }
            _ => {}
        }
        vec![]
    }

    pub fn draw(&self, out: &mut DrawList) {
        out.fill(Rect::new(0., 0., self.size.0, self.size.1), SCRIM);
        panel(out, self.rect, &tr("ui.disposal.title"));
        let held = self.held.clone().unwrap_or_else(|| tr("ui.disposal.empty"));
        out.text(
            self.rect.x + PAD,
            self.rect.y + 32.,
            &held,
            TEXT_SIZE,
            TEXT,
            Align::Left,
        );
        let recent = tr_args("ui.disposal.recent", &[("n", &self.stacks.to_string())]);
        out.text(
            self.rect.x + PAD,
            self.rect.y + 56.,
            &recent,
            TEXT_SIZE,
            TEXT_DIM,
            Align::Left,
        );
        for (r, active, label) in self.controls() {
            button(
                out,
                r,
                &tr(label),
                r.contains(self.pointer.0, self.pointer.1),
                active,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn click(s: &mut Screen, x: f32, y: f32) -> Vec<UiAction> {
        s.event(&UiEvent::Move { x, y });
        s.event(&UiEvent::Press {
            button: Button::Left,
            shift: false,
        })
    }

    #[test]
    fn only_explicit_confirm_or_recover_submits() {
        let mut s = Screen::new((392., 162.), Some("石头 × 3".into()), 2);
        assert!(s.event(&UiEvent::Key(Key::Enter)).is_empty());
        assert_eq!(
            click(&mut s, 90., 99.),
            [UiAction::Dispose { recover: false }, UiAction::Closed]
        );
        assert_eq!(
            click(&mut s, 300., 99.),
            [UiAction::Dispose { recover: true }, UiAction::Closed]
        );
        assert_eq!(click(&mut s, 90., 129.), [UiAction::Closed]);
        assert_eq!(s.event(&UiEvent::Key(Key::Escape)), [UiAction::Closed]);
    }
    #[test]
    fn no_held_item_and_no_records_disable_both_buttons() {
        let mut s = Screen::new((392., 162.), None, 0);
        assert!(click(&mut s, 90., 99.).is_empty());
        assert!(click(&mut s, 300., 99.).is_empty());
    }
}
