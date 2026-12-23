//! 供料终端：按装配台和机器分组，查看、放入和取下工艺卡。
//!
//! 界面不认识库网。点有卡的格交出 [`UiAction::PatternTake`]，点空格交出
//! [`UiAction::PatternPut`]（放哪张由外壳按手持物品决定），之后用
//! [`ProviderScreen::set_groups`] 换上新状态。

use mw_items::{ItemId, ItemRegistry};

use crate::action::UiAction;
use crate::draw::{Align, DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::metal::{metal_panel, scrollbar, well};
use crate::pattern_screen::draw::icon;
use crate::theme::*;
use crate::ui_audio::UiSound;
use crate::widgets::tooltip_lines;

/// 一张卡：各项是（物品编号，数量），产物第一项是主产物。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardRow {
    pub inputs: Vec<(u32, u64)>,
    pub outputs: Vec<(u32, u64)>,
}

/// 一组：一台装配台或一个供料口。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardGroup {
    pub name: String,
    pub slots: Vec<Option<CardRow>>,
}

const COLS: usize = 8;
const VISIBLE: usize = 4;
const CELL: f32 = SLOT_SIZE;
const PITCH: f32 = CELL + 2.0;
const HEAD: f32 = 18.0;
const GROUP_H: f32 = HEAD + PITCH + 4.0;
const BAR_W: f32 = 12.0;

pub struct ProviderScreen {
    groups: Vec<CardGroup>,
    first: usize,
    rect: Rect,
    size: (f32, f32),
    pointer: (f32, f32),
    sounds: Vec<UiSound>,
}

impl ProviderScreen {
    pub fn new(size: (f32, f32), groups: Vec<CardGroup>) -> Self {
        let w = 2.0 * PAD + COLS as f32 * PITCH - 2.0 + 6.0 + BAR_W;
        let h = 30.0 + VISIBLE as f32 * GROUP_H + PAD;
        let rect = Rect::new(
            ((size.0 - w) / 2.0).floor().max(0.0),
            ((size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        );
        Self {
            groups,
            first: 0,
            rect,
            size,
            pointer: (0.0, 0.0),
            sounds: Vec::new(),
        }
    }

    /// 取出并清空本页待播放的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    pub(crate) fn panel_rect(&self) -> Rect {
        self.rect
    }

    pub fn groups(&self) -> &[CardGroup] {
        &self.groups
    }

    pub fn set_groups(&mut self, groups: Vec<CardGroup>) {
        self.groups = groups;
        self.first = self.first.min(self.max_first());
    }

    fn max_first(&self) -> usize {
        self.groups.len().saturating_sub(VISIBLE)
    }

    /// 可见第 `row` 组的第 `slot` 格。
    pub fn slot_rect(&self, row: usize, slot: usize) -> Rect {
        Rect::new(
            self.rect.x + PAD + slot as f32 * PITCH,
            self.rect.y + 30.0 + row as f32 * GROUP_H + HEAD,
            CELL,
            CELL,
        )
    }

    /// 指针下的（组下标，格下标）。
    fn hit(&self) -> Option<(usize, usize)> {
        let (x, y) = self.pointer;
        (0..VISIBLE.min(self.groups.len() - self.first)).find_map(|row| {
            let slots = self.groups[self.first + row].slots.len().min(COLS);
            (0..slots)
                .find(|&s| self.slot_rect(row, s).contains(x, y))
                .map(|s| (self.first + row, s))
        })
    }

    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        match *ev {
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(UiSound::Back);
                return vec![UiAction::Closed];
            }
            UiEvent::Move { x, y } => self.pointer = (x, y),
            UiEvent::Scroll(d) => {
                let max = self.max_first() as i64;
                self.first = (self.first as i64 + i64::from(d)).clamp(0, max) as usize;
            }
            UiEvent::Press { button, .. } if button != Button::Middle => {
                if let Some((group, slot)) = self.hit() {
                    let filled = self.groups[group].slots[slot].is_some();
                    self.sounds.push(UiSound::Click);
                    return vec![if filled {
                        UiAction::PatternTake { group, slot }
                    } else {
                        UiAction::PatternPut { group, slot }
                    }];
                }
            }
            _ => {}
        }
        vec![]
    }

    pub fn draw(&self, items: &ItemRegistry, out: &mut DrawList) {
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        metal_panel(out, self.rect, &crate::i18n::tr("ui.provider.title"));
        if self.groups.is_empty() {
            let text = crate::i18n::tr("ui.provider.empty");
            let at = (self.rect.x + PAD, self.rect.y + 40.0);
            out.text(at.0, at.1, &text, TEXT_SIZE, TEXT_DIM, Align::Left);
        }
        let hovered = self.hit();
        for (row, g) in self
            .groups
            .iter()
            .skip(self.first)
            .take(VISIBLE)
            .enumerate()
        {
            let head = self.slot_rect(row, 0);
            out.text(
                head.x,
                head.y - HEAD + 3.0,
                &g.name,
                TEXT_SIZE + 1.0,
                TEXT,
                Align::Left,
            );
            for (s, card) in g.slots.iter().take(COLS).enumerate() {
                let r = self.slot_rect(row, s);
                well(out, r, hovered == Some((self.first + row, s)));
                if let Some(&(item, _)) = card.as_ref().and_then(|c| c.outputs.first()) {
                    icon(out, items, r, item);
                }
            }
        }
        let track = Rect::new(
            self.rect.right() - PAD - BAR_W,
            self.rect.y + 30.0,
            BAR_W,
            VISIBLE as f32 * GROUP_H - 4.0,
        );
        scrollbar(out, track, self.first, self.groups.len(), VISIBLE);
        self.draw_tip(items, out);
    }

    fn draw_tip(&self, items: &ItemRegistry, out: &mut DrawList) {
        let Some((group, slot)) = self.hit() else {
            return;
        };
        let name = |&(item, n): &(u32, u64)| {
            let known = (item as usize) < items.len();
            let name = if known {
                crate::i18n::item_def_name(items.get(ItemId(item)))
            } else {
                format!("#{item}")
            };
            format!("  {name} × {n}")
        };
        let mut lines = Vec::new();
        match &self.groups[group].slots[slot] {
            Some(c) => {
                lines.push(crate::i18n::tr("ui.provider.tip.makes"));
                lines.extend(c.outputs.iter().map(name));
                lines.push(crate::i18n::tr("ui.provider.tip.needs"));
                lines.extend(c.inputs.iter().map(name));
                lines.push(crate::i18n::tr("ui.provider.tip.take"));
            }
            None => lines.push(crate::i18n::tr("ui.provider.tip.put")),
        }
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        tooltip_lines(out, &refs, self.pointer.0, self.pointer.1, self.size);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::DrawCmd;
    use crate::skin::Look;

    #[test]
    fn provider_adapts_to_light_look_and_emits_sounds() {
        let items = ItemRegistry::from_json(r#"{"items":[]}"#).unwrap();
        let mut s = ProviderScreen::new(
            (800.0, 600.0),
            vec![CardGroup {
                name: "g".into(),
                slots: vec![None],
            }],
        );
        let mut out = DrawList {
            look: Look::Light,
            ..Default::default()
        };
        s.draw(&items, &mut out);
        assert!(s.take_sounds().is_empty());
        assert!(out.cmds.iter().all(|c| match c {
            DrawCmd::Fill { color, .. } => *color != STEEL && *color != WELL,
            _ => true,
        }));
        let r = s.slot_rect(0, 0);
        s.event(&UiEvent::Move {
            x: r.x + 2.0,
            y: r.y + 2.0,
        });
        assert_eq!(
            s.event(&UiEvent::Press {
                button: Button::Left,
                shift: false,
            }),
            [UiAction::PatternPut { group: 0, slot: 0 }]
        );
        assert_eq!(s.take_sounds(), [UiSound::Click]);
        assert_eq!(s.event(&UiEvent::Key(Key::Escape)), [UiAction::Closed]);
        assert_eq!(s.take_sounds(), [UiSound::Back]);
    }
}
