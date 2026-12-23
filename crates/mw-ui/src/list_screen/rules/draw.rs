//! 规则卡片编辑器的画法。

use super::{live, select, Editor, ListScreen};
use crate::draw::{Align, DrawList, Rect};
use crate::i18n::{tr, tr_args};
use crate::theme::*;
use crate::widgets::{button, draw_focus_ring, grid_rects, panel, slot, text_field};
use mw_filter::{Cond, Join, Mode, Rule};
use mw_items::{ItemId, ItemRegistry, ItemStack};

fn passes(n: usize) -> String {
    tr_args("ui.rule.passes", &[("n", &n.to_string())])
}

fn mode_name(mode: Mode) -> String {
    tr(match mode {
        Mode::White => "ui.rule.white",
        Mode::Black => "ui.rule.black",
    })
}

/// 名单页上一行规则的摘要：名单类型和放行种数。
pub(in super::super) fn summary(text: &str, reg: &ItemRegistry) -> String {
    if text.starts_with(mw_filter::SCRIPT_PREFIX) {
        return tr("ui.rule.scripted");
    }
    match Rule::parse(text) {
        Ok(rule) => format!(
            "{} · {}",
            mode_name(rule.mode),
            passes(select(&rule, reg).len())
        ),
        Err(_) => tr("ui.rule.button"),
    }
}

/// 条件名与取值的显示。
fn describe(cond: &Cond, reg: &ItemRegistry) -> (String, String) {
    let (field, value) = match cond {
        Cond::Item(key) => (
            "ui.rule.item",
            reg.id(key)
                .map_or_else(|| key.clone(), |id| reg.get(id).name.clone()),
        ),
        Cond::Name(v) => ("ui.rule.name", v.clone()),
        Cond::Key(v) => ("ui.rule.key", v.clone()),
        Cond::Category(c) => ("ui.rule.cat", tr(&format!("ui.rule.cat_{c}"))),
        Cond::StackBelow(n) => ("ui.rule.stack", n.to_string()),
        Cond::Food => ("ui.rule.food", String::new()),
        Cond::Tool => ("ui.rule.tool", String::new()),
    };
    (tr(field), value)
}

impl ListScreen {
    pub(in super::super) fn draw_editor(
        &self,
        editor: &Editor,
        reg: &ItemRegistry,
        out: &mut DrawList,
    ) {
        let l = self.layout(editor);
        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        let label = &self.rows[editor.row].label;
        panel(out, l.panel, &tr_args("ui.rule.title", &[("row", label)]));
        button(
            out,
            l.mode,
            &mode_name(editor.rule.mode),
            hover(l.mode),
            true,
        );
        let join = tr(match editor.rule.join {
            Join::All => "ui.rule.all",
            Join::Any => "ui.rule.any",
        });
        button(out, l.join, &join, hover(l.join), true);
        for (i, ([not, field, value, del], card)) in
            l.cards.iter().zip(&editor.rule.cards).enumerate()
        {
            let yes = tr(if card.not {
                "ui.rule.no"
            } else {
                "ui.rule.yes"
            });
            let (name, text) = describe(&card.cond, reg);
            button(out, *not, &yes, hover(*not), true);
            button(out, *field, &name, hover(*field), true);
            if !matches!(card.cond, Cond::Food | Cond::Tool) {
                let on = editor.focus == Some(i);
                if matches!(card.cond, Cond::Name(_) | Cond::Key(_)) {
                    let hint = tr("ui.rule.type");
                    text_field(out, *value, &text, &hint, on, hover(*value));
                } else {
                    out.fill(*value, if hover(*value) { SLOT_HOVER } else { SLOT });
                    out.frame(*value, PANEL_EDGE, 1.0);
                    if on {
                        draw_focus_ring(out, *value);
                    }
                    let (shown, color) = match (&card.cond, text.is_empty()) {
                        (Cond::Item(_), true) => (tr("ui.rule.pick"), TEXT_DIM),
                        (_, true) if !on => (tr("ui.rule.type"), TEXT_DIM),
                        _ => (text, TEXT),
                    };
                    let (x, y) = (value.x + 6.0, value.y + 4.0);
                    out.text(x, y, shown, TEXT_SIZE, color, Align::Left);
                }
            }
            button(out, *del, "×", hover(*del), true);
        }
        button(out, l.add, &tr("ui.rule.add"), hover(l.add), true);
        self.draw_preview(editor, reg, out, (l.panel.x + PAD, l.preview_y));
        for (r, &id) in l.candidates.iter().zip(&self.candidates) {
            slot(out, reg, *r, Some(ItemStack::new(id, 1)), hover(*r), false);
        }
        let [ok, code, remove, back] = l.buttons;
        for (r, key) in [
            (ok, "ui.rule.ok"),
            (code, "ui.rule.code"),
            (remove, "ui.rule.remove"),
            (back, "ui.rule.back"),
        ] {
            if r.w > 0.0 {
                button(out, r, &tr(key), hover(r), true);
            }
        }
    }

    /// 放行种数和头几种放行的物品。
    fn draw_preview(
        &self,
        editor: &Editor,
        reg: &ItemRegistry,
        out: &mut DrawList,
        (x, y): (f32, f32),
    ) {
        let Some(rule) = live(&editor.rule) else {
            let text = tr("ui.rule.empty");
            out.text(x, y, text, TEXT_SIZE, TEXT_DIM, Align::Left);
            return;
        };
        let mut cache = editor.preview.borrow_mut();
        if cache.as_ref().is_none_or(|c| c.0 != rule) {
            let ids = select(&rule, reg);
            *cache = Some((rule, ids));
        }
        let Some((_, ids)) = cache.as_ref() else {
            return;
        };
        out.text(x, y, passes(ids.len()), TEXT_SIZE, TEXT, Align::Left);
        let cells = grid_rects(x, y + 16.0, super::super::COLS, 1);
        for (r, &id) in cells.into_iter().zip(ids) {
            let stack = Some(ItemStack::new(ItemId(id), 1));
            let hover = r.contains(self.pointer.0, self.pointer.1);
            slot(out, reg, r, stack, hover, false);
        }
    }
}
