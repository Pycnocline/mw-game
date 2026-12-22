//! 名单页里的规则卡片编辑器：名单类型、组合方式、几张条件卡片，以及放行预览。
//!
//! 只改界面里的草稿；点“确定”写回那一行，名单页点“应用”时随 [`super::ListChoice`] 送出。
//! 值为空的卡片不算数，一张有效卡片都没有时等于删除规则，免得把管线整个关掉。

mod code;
mod draw;

use super::ListScreen;
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::theme::*;
use mw_filter::{Card, Cond, ItemFacts, Join, Mode, Rule, MAX_TEXT};
use mw_items::{ItemId, ItemRegistry};
use std::cell::RefCell;

pub(super) use draw::summary;

/// 界面里最多摆几张卡片。
const MAX_ROWS: usize = 8;
/// 文字条件最多几个字。
const MAX_CHARS: usize = 24;
const CARD_H: f32 = 24.0;
const WIDTH: f32 = 380.0;
const CATEGORIES: [&str; 5] = ["material", "device", "block", "tool", "other"];

pub(super) struct Editor {
    row: usize,
    rule: Rule,
    /// 正在输入文字或等着点物品的卡片。
    focus: Option<usize>,
    /// 预览缓存：规则文本与放行的物品。
    preview: RefCell<Option<(Rule, Vec<u32>)>>,
}

fn facts(reg: &ItemRegistry, id: ItemId) -> ItemFacts<'_> {
    let def = reg.get(id);
    ItemFacts {
        key: &def.key,
        name: &def.name,
        category: def.category.id(),
        stack: def.max_stack,
        food: def.food.is_some(),
        tool: def.tool.is_some(),
    }
}

fn select(rule: &Rule, reg: &ItemRegistry) -> Vec<u32> {
    rule.select(reg.ids().map(|id| (id.0, facts(reg, id))))
}

/// 这张卡片的值还空着，不参与判定。
fn blank(card: &Card) -> bool {
    matches!(&card.cond, Cond::Item(v) | Cond::Name(v) | Cond::Key(v) if v.is_empty())
}

/// 去掉空卡片后的规则；一张有效卡片都没有时为 `None`。
fn live(rule: &Rule) -> Option<Rule> {
    let mut out = rule.clone();
    out.cards.retain(|c| !blank(c));
    (!out.cards.is_empty()).then_some(out)
}

/// 换到下一种条件。
fn next_cond(cond: &Cond) -> Cond {
    match cond {
        Cond::Name(_) => Cond::Item(String::new()),
        Cond::Item(_) => Cond::Category(CATEGORIES[0].into()),
        Cond::Category(_) => Cond::StackBelow(64),
        Cond::StackBelow(_) => Cond::Food,
        Cond::Food => Cond::Tool,
        Cond::Tool => Cond::Key(String::new()),
        Cond::Key(_) => Cond::Name(String::new()),
    }
}

/// 编辑器各控件的位置。
struct Layout {
    panel: Rect,
    mode: Rect,
    join: Rect,
    /// 每张卡片的“要/不要”、条件、取值、删除。
    cards: Vec<[Rect; 4]>,
    add: Rect,
    preview_y: f32,
    candidates: Vec<Rect>,
    buttons: [Rect; 4],
}

impl ListScreen {
    pub(super) fn open_editor(&mut self, row: usize) {
        let rule = self.rows[row]
            .rule
            .as_deref()
            .and_then(|t| Rule::parse(t).ok())
            .unwrap_or(Rule {
                mode: Mode::White,
                join: Join::All,
                cards: vec![Card {
                    not: false,
                    cond: Cond::Name(String::new()),
                }],
            });
        self.editor = Some(Editor {
            row,
            rule,
            focus: Some(0),
            preview: RefCell::new(None),
        });
    }

    fn layout(&self, editor: &Editor) -> Layout {
        let rows = editor.rule.cards.len().min(MAX_ROWS);
        let cand_rows = self.candidates.len().div_ceil(super::COLS).min(3);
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
        let mut candidates =
            crate::widgets::grid_rects(x, preview_y + 18.0 + step + 6.0, super::COLS, cand_rows);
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

    /// 返回值是要转去代码编辑的行。
    pub(super) fn editor_event(&mut self, ev: &UiEvent) -> Option<usize> {
        match *ev {
            UiEvent::Move { x, y } => self.pointer = (x, y),
            UiEvent::Key(Key::Escape) => self.editor = None,
            UiEvent::Key(Key::Enter) => self.confirm_rule(),
            UiEvent::Char(c) if !c.is_control() => self.type_char(c),
            UiEvent::Key(Key::Backspace) => self.backspace(),
            UiEvent::Press {
                button: Button::Left,
                ..
            } => return self.editor_click(),
            _ => {}
        }
        None
    }

    fn focused(&mut self) -> Option<&mut Cond> {
        let editor = self.editor.as_mut()?;
        let i = editor.focus?;
        editor.rule.cards.get_mut(i).map(|c| &mut c.cond)
    }

    fn type_char(&mut self, c: char) {
        match self.focused() {
            Some(Cond::Name(v) | Cond::Key(v)) if v.chars().count() < MAX_CHARS => v.push(c),
            Some(Cond::StackBelow(n)) => {
                if let Some(d) = c.to_digit(10) {
                    *n = n.saturating_mul(10).saturating_add(d).min(9999);
                }
            }
            _ => {}
        }
    }

    fn backspace(&mut self) {
        match self.focused() {
            Some(Cond::Name(v) | Cond::Key(v)) => {
                v.pop();
            }
            // 指定物品一次清掉整个键。
            Some(Cond::Item(v)) => v.clear(),
            Some(Cond::StackBelow(n)) => *n /= 10,
            _ => {}
        }
    }

    fn confirm_rule(&mut self) {
        let Some(editor) = self.editor.take() else {
            return;
        };
        let text = live(&editor.rule).map(|r| r.encode());
        // 太长的规则存不下，保留编辑器让玩家删短。
        if text.as_ref().is_some_and(|t| t.len() > MAX_TEXT) {
            self.editor = Some(editor);
            return;
        }
        self.rows[editor.row].rule = text;
    }

    fn editor_click(&mut self) -> Option<usize> {
        let editor = self.editor.as_ref()?;
        let layout = self.layout(editor);
        let (x, y) = self.pointer;
        let row = editor.row;
        let [ok, code, remove, back] = layout.buttons;
        if ok.contains(x, y) {
            self.confirm_rule();
            return None;
        }
        if code.contains(x, y) {
            self.editor = None;
            return Some(row);
        }
        if remove.contains(x, y) {
            self.rows[row].rule = None;
            self.editor = None;
            return None;
        }
        if back.contains(x, y) {
            self.editor = None;
            return None;
        }
        let picked = layout.candidates.iter().position(|r| r.contains(x, y));
        let picked = picked.and_then(|i| self.keys.get(i).cloned());
        let editor = self.editor.as_mut()?;
        if let Some(key) = picked {
            // 点物品：填进正在等物品的“指定物品”卡片。
            if let Some(card) = editor.focus.and_then(|i| editor.rule.cards.get_mut(i)) {
                if let Cond::Item(v) = &mut card.cond {
                    *v = key;
                }
            }
            return None;
        }
        let rule = &mut editor.rule;
        if layout.mode.contains(x, y) {
            rule.mode = match rule.mode {
                Mode::White => Mode::Black,
                Mode::Black => Mode::White,
            };
        } else if layout.join.contains(x, y) {
            rule.join = match rule.join {
                Join::All => Join::Any,
                Join::Any => Join::All,
            };
        } else if layout.add.contains(x, y) && rule.cards.len() < MAX_ROWS {
            rule.cards.push(Card {
                not: false,
                cond: Cond::Name(String::new()),
            });
            editor.focus = Some(rule.cards.len() - 1);
        }
        for (i, [not, field, value, del]) in layout.cards.into_iter().enumerate() {
            let card = &mut rule.cards[i];
            if not.contains(x, y) {
                card.not = !card.not;
            } else if field.contains(x, y) {
                card.cond = next_cond(&card.cond);
                editor.focus = Some(i);
            } else if value.contains(x, y) {
                editor.focus = Some(i);
                if let Cond::Category(c) = &mut card.cond {
                    let at = CATEGORIES.iter().position(|k| k == c).unwrap_or(0);
                    *c = CATEGORIES[(at + 1) % CATEGORIES.len()].into();
                }
            } else if del.contains(x, y) {
                rule.cards.remove(i);
                editor.focus = None;
                break;
            }
        }
        None
    }
}
