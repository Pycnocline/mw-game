//! 工艺卡编码终端的输入事件、点击与滚轮处理。

use super::*;

impl PatternScreen {
    fn click(&mut self, button: Button) -> Vec<UiAction> {
        let (x, y) = self.pointer;
        if let Some(i) = self.hit(COLS * PICK_ROWS, |i| self.pick_rect(i)) {
            self.ghost = self.found.get(self.first * COLS + i).map(|id| id.0);
            if self.ghost.is_some() {
                self.sounds.push(UiSound::Click);
            }
            return vec![];
        }
        if self.mode_rect().contains(x, y) {
            self.cells = PatternCells {
                processing: !self.cells.processing,
                ..PatternCells::default()
            };
            self.sounds.push(UiSound::Tab);
            return self.changed();
        }
        if self.clear_rect().contains(x, y) {
            self.ghost = None;
            self.cells = PatternCells {
                processing: self.cells.processing,
                ..PatternCells::default()
            };
            self.sounds.push(UiSound::Click);
            return self.changed();
        }
        if self.write_rect().contains(x, y) {
            if !self.is_ready() {
                self.sounds.push(UiSound::Denied);
                return vec![];
            }
            self.sounds.push(UiSound::Click);
            return vec![UiAction::PatternWrite(Box::new(self.cells.clone()))];
        }
        let ghost = self.ghost;
        let Some(cell) = self.cell_at() else {
            return vec![];
        };
        let new = match (button, ghost) {
            (Button::Right, _) => None,
            (_, Some(g)) => Some((g, 1)),
            (_, None) => return vec![],
        };
        if *cell == new {
            return vec![];
        }
        *cell = new;
        self.sounds.push(UiSound::Click);
        self.changed()
    }

    fn scroll(&mut self, d: i32) -> Vec<UiAction> {
        let step = if self.shift { 10 } else { 1 };
        if self.cells.processing {
            if let Some(Some((_, n))) = self.cell_at() {
                let new = (i64::from(*n) - i64::from(d.signum()) * step)
                    .clamp(1, i64::from(MAX_COUNT)) as u32;
                if new == *n {
                    return vec![];
                }
                *n = new;
                return self.changed();
            }
        }
        let max = self.max_first() as i64;
        self.first = (self.first as i64 + i64::from(d)).clamp(0, max) as usize;
        vec![]
    }

    pub fn event(&mut self, ev: &UiEvent, items: &ItemRegistry) -> Vec<UiAction> {
        match *ev {
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(UiSound::Back);
                return vec![UiAction::Closed];
            }
            UiEvent::Move { x, y } => self.pointer = (x, y),
            UiEvent::Scroll(d) => return self.scroll(d),
            UiEvent::Char(c) if !c.is_control() && self.search.chars().count() < 24 => {
                self.search.push(c);
                self.found = search(items, &self.search);
                self.first = 0;
            }
            UiEvent::Key(Key::Backspace) if self.search.pop().is_some() => {
                self.found = search(items, &self.search);
                self.first = 0;
            }
            UiEvent::Press { button, shift } => {
                self.shift = shift;
                if button != Button::Middle {
                    return self.click(button);
                }
            }
            _ => {}
        }
        vec![]
    }
}
