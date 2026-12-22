//! 新建世界页的绘制。布局与输入在 `create.rs`。

use crate::draw::{Align, DrawList, Rect};
use crate::theme::*;
use crate::title::create::CreatePage;
use crate::title::WorldProfileKind;
use crate::widgets::{button, draw_focus_ring, panel};

impl CreatePage {
    pub(super) fn draw(&self, out: &mut DrawList) {
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        let p = self.panel_rect();
        panel(out, p, &crate::i18n::tr("ui.title.create_title"));
        out.text(
            p.x + PAD,
            p.y + 48.0,
            crate::i18n::tr("ui.title.seed_label"),
            TEXT_SIZE,
            TEXT_DIM,
            Align::Left,
        );
        let field = self.field();
        out.fill(field, SLOT);
        out.frame(field, ACCENT_DIM, 1.0);
        let shown = if self.buf.is_empty() {
            (crate::i18n::tr("ui.title.seed_hint"), TEXT_DIM)
        } else {
            (format!("{}_", self.buf), TEXT)
        };
        out.text(
            field.x + 6.0,
            field.y + 7.0,
            shown.0,
            TEXT_SIZE,
            shown.1,
            Align::Left,
        );
        out.text(
            p.x + PAD,
            p.y + 114.0,
            crate::i18n::tr("ui.title.profile_label"),
            TEXT_SIZE,
            TEXT_DIM,
            Align::Left,
        );
        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        let profile_btn = self.profile_button();
        button(
            out,
            profile_btn,
            &crate::i18n::tr(self.profile.label_key()),
            hover(profile_btn) || self.focus == Some(0),
            true,
        );
        let terrain_btn = self.terrain_button();
        let terrain = if self.flat && self.can_pick_terrain() {
            "ui.title.terrain_flat"
        } else {
            "ui.title.terrain_normal"
        };
        button(
            out,
            terrain_btn,
            &crate::i18n::tr(terrain),
            hover(terrain_btn) || self.focus == Some(1),
            self.can_pick_terrain(),
        );
        let note = match self.profile {
            WorldProfileKind::Stable => self.flat.then_some("ui.title.terrain_flat_note"),
            WorldProfileKind::Test => Some("ui.title.profile_test_warn"),
            WorldProfileKind::Expedition => Some("ui.title.profile_expedition_note"),
        };
        if let Some(key) = note {
            out.text(
                p.x + PAD,
                p.y + 172.0,
                crate::i18n::tr(key),
                TEXT_SIZE,
                WARN,
                Align::Left,
            );
        }
        let create_idx = 2 + self.available.indices().count();
        if create_idx > 2 {
            out.text(
                p.x + PAD,
                p.y + 196.0,
                crate::i18n::tr("ui.title.packs_label"),
                TEXT_SIZE,
                TEXT_DIM,
                Align::Left,
            );
        }
        for (slot, index) in self.available.indices().enumerate() {
            let r = self.pack_button(slot);
            let label = self.pack_label(index);
            button(
                out,
                r,
                &label,
                hover(r) || self.focus == Some(2 + slot),
                true,
            );
        }
        let (create, back) = self.buttons();
        button(
            out,
            create,
            &crate::i18n::tr("ui.title.create"),
            hover(create) || self.focus == Some(create_idx),
            true,
        );
        button(
            out,
            back,
            &crate::i18n::tr("ui.manage.back"),
            hover(back) || self.focus == Some(create_idx + 1),
            true,
        );
        if let Some(r) = match self.focus {
            Some(0) => Some(profile_btn),
            Some(1) => Some(terrain_btn),
            Some(i) if i < create_idx => Some(self.pack_button(i - 2)),
            Some(i) if i == create_idx => Some(create),
            Some(_) => Some(back),
            None => None,
        } {
            draw_focus_ring(out, r);
        }
    }
}
