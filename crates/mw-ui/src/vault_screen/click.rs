//! 点击终端网格与侧栏。

use super::*;

impl VaultScreen {
    pub(super) fn click(&mut self, shift: bool, button: Button) -> Vec<UiAction> {
        let (x, y) = self.pointer;
        if let Some(i) = (0..COLS * self.lines).find(|&i| self.cell_rect(i).contains(x, y)) {
            let Some(row) = self.row_at(i) else {
                return vec![];
            };
            // 能做的物品：库里没有时点一下下单，有库存时中键下单。
            if row.craftable && (row.count == 0 || button == Button::Middle) {
                return vec![UiAction::OrderOpen { item: row.key }];
            }
            let unit = if row.fluid { BUCKET_ML } else { STACK };
            let amount = match (button, shift) {
                (_, true) => row.count,
                (Button::Right, _) => (unit / 2).max(1),
                _ => unit,
            };
            return vec![UiAction::VaultTake {
                fluid: row.fluid,
                key: row.key,
                amount: amount.min(row.count),
            }];
        }
        if self.side_rect(JOBS_BUTTON).contains(x, y) {
            return vec![UiAction::OrderJobs];
        }
        if let Some(i) = (0..3).find(|&i| self.side_rect(i).contains(x, y)) {
            match i {
                0 => {
                    self.query.tab = match self.query.tab {
                        VaultTab::Both => VaultTab::Items,
                        VaultTab::Items => VaultTab::Fluids,
                        VaultTab::Fluids => VaultTab::Both,
                    }
                }
                1 => {
                    self.query.sort = match self.query.sort {
                        VaultSort::Name => VaultSort::Count,
                        VaultSort::Count => VaultSort::Name,
                    }
                }
                _ => self.query.descending = !self.query.descending,
            }
            self.first = 0;
            return self.changed();
        }
        if let Some(a) = self.craft_click(shift, button) {
            return a;
        }
        let track = self.track();
        if track.contains(x, y) {
            let frac = ((y - track.y) / track.h).clamp(0.0, 1.0);
            self.first = (frac * self.max_first() as f32).round() as usize;
            return vec![];
        }
        vec![]
    }
}
