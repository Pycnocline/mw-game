//! 调度节点的手持物品按钮。程序字节不经过窗口。

use super::{button, DrawList, Rect, RouteChoice, RouteScreen, UiAction, UiSound, PAD};
use crate::i18n::{tr, tr_args};

pub(super) enum Hand {
    Disk { loaded: bool, blank: Option<usize> },
}

impl RouteScreen {
    fn set_hand(&mut self, hand: Hand) {
        if self.hand.is_none() {
            self.rect.h += 28.0;
            self.rect.y = ((self.size.1 - self.rect.h) * 0.5).floor().max(0.0);
        }
        self.hand = Some(hand);
    }

    /// 显示手持盘的操作。空白目标格是零起算的主背包格号，按钮按一开始显示。
    pub fn show_disk(&mut self, loaded: bool, blank: Option<usize>) {
        self.set_hand(Hand::Disk { loaded, blank });
    }

    pub(super) fn hand_button(&self, i: usize) -> Rect {
        let w = (self.rect.w - 2.0 * PAD - 8.0) / 3.0;
        Rect::new(
            self.rect.x + PAD + i as f32 * (w + 4.0),
            self.bottom_btns().0.y - 27.0,
            w,
            22.0,
        )
    }

    fn hand_command(&self, i: usize) -> Option<String> {
        match self.hand.as_ref()? {
            Hand::Disk { loaded, blank } => match i {
                0 => Some("disk:write".into()),
                1 if *loaded => Some("disk:load".into()),
                2 if *loaded => Some(format!("disk:copy:{}", (*blank)?)),
                _ => None,
            },
        }
    }

    pub(super) fn hand_click(&mut self, x: f32, y: f32) -> Option<Vec<UiAction>> {
        self.hand.as_ref()?;
        let i = (0..3).find(|&i| self.hand_button(i).contains(x, y))?;
        let Some(cmd) = self.hand_command(i) else {
            self.sounds.push(UiSound::Denied);
            return Some(vec![]);
        };
        self.sounds.push(UiSound::Click);
        let lines = vec![cmd];
        Some(vec![
            UiAction::ApplyRoute(RouteChoice { lines }),
            UiAction::Closed,
        ])
    }

    pub(super) fn draw_hand(&self, out: &mut DrawList) {
        let labels = match &self.hand {
            None => return,
            Some(Hand::Disk { blank, .. }) => [
                tr("ui.route.disk.write"),
                tr("ui.route.disk.load"),
                blank.map_or_else(
                    || tr("ui.route.disk.missing"),
                    |i| tr_args("ui.route.disk.copy", &[("n", &(i + 1).to_string())]),
                ),
            ],
        };
        for (i, label) in labels.iter().enumerate() {
            let r = self.hand_button(i);
            let hover = r.contains(self.pointer.0, self.pointer.1);
            button(out, r, label, hover, self.hand_command(i).is_some());
        }
    }
}
