//! 规则卡片编辑器的控件几何布局。

use super::*;

/// 编辑器各控件的位置。
pub(super) struct Layout {
    pub(super) panel: Rect,
    pub(super) mode: Rect,
    pub(super) join: Rect,
    /// 每张卡片的“要/不要”、条件、取值、删除。
    pub(super) cards: Vec<[Rect; 4]>,
    pub(super) add: Rect,
    pub(super) preview_y: f32,
    pub(super) candidates: Vec<Rect>,
    pub(super) buttons: [Rect; 4],
}

impl ListScreen {
    pub(super) fn layout(&self, editor: &Editor) -> Layout {
        let rows = editor.rule.cards.len().min(MAX_ROWS);
        let cand_rows = self.candidates.len().div_ceil(super::super::COLS).min(3);
        let step = SLOT_SIZE + SLOT_GAP;
        let h = 28.0
            + 30.0
            + rows as f32 * CARD_H
            + 28.0
            + 18.0
            + step
            + 6.0
            + cand_rows as f32 * step
            + 36.0
            + PAD;
        let panel = Rect::new(
            ((self.size.0 - WIDTH) / 2.0).floor().max(0.0),
            ((self.size.1 - h) / 2.0).floor().max(0.0),
            WIDTH,
            h,
        );
        let x = panel.x + PAD;
        let inner = WIDTH - 2.0 * PAD;
        let top = panel.y + 28.0;
        let cards = (0..rows)
            .map(|i| {
                let y = top + 30.0 + i as f32 * CARD_H;
                [
                    Rect::new(x, y, 44.0, 20.0),
                    Rect::new(x + 48.0, y, 80.0, 20.0),
                    Rect::new(x + 132.0, y, inner - 132.0 - 24.0, 20.0),
                    Rect::new(x + inner - 20.0, y, 20.0, 20.0),
                ]
            })
            .collect();
        let add_y = top + 30.0 + rows as f32 * CARD_H;
        let preview_y = add_y + 28.0;
        let mut candidates = crate::widgets::grid_rects(
            x,
            preview_y + 18.0 + step + 6.0,
            super::super::COLS,
            cand_rows,
        );
        candidates.truncate(self.candidates.len());
        let by = panel.bottom() - PAD - 26.0;
        Layout {
            panel,
            mode: Rect::new(x, top, inner / 2.0 - 2.0, 22.0),
            join: Rect::new(x + inner / 2.0 + 2.0, top, inner / 2.0 - 2.0, 22.0),
            cards,
            add: Rect::new(x, add_y, inner, 22.0),
            preview_y,
            candidates,
            buttons: self.editor_buttons(x, by, inner),
        }
    }
}
