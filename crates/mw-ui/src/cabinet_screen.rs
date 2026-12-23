//! 通用机柜窗口：自上而下是整柜的插槽（最上面的行是最高一格），服务器一行展开处理器、内存和软件。
//!
//! 界面不认识机柜规则。外壳给出 [`CabinetData`]，点一行交出 [`UiAction::CabinetClick`]，
//! 装入还是拆下由外壳按手持物品决定，处理后用 [`CabinetScreen::set`] 换上新内容。

use mw_items::{ItemId, ItemRegistry};

use crate::action::UiAction;
use crate::draw::{Color, DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::metal::{metal_panel, plate, well};
use crate::theme::*;
use crate::ui_audio::UiSound;
use crate::widgets::tooltip_lines;

/// 一件部件：物品编号和显示名。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CabinetPart {
    pub item: u32,
    pub name: String,
}

/// 窗口要显示的整柜。每个插槽：空（没有项）、定制机（一项）、服务器（机箱、处理器、内存、软件）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CabinetData {
    /// 自下而上。
    pub slots: Vec<Vec<Option<CabinetPart>>>,
    pub units: u32,
    pub order_slots: u32,
    pub power: u32,
}

const WIDTH: f32 = 236.0;
const ROW: f32 = 30.0;
const CELL: f32 = 24.0;
const HEAD: f32 = 58.0;

pub struct CabinetScreen {
    data: CabinetData,
    rect: Rect,
    size: (f32, f32),
    pointer: (f32, f32),
    sounds: Vec<UiSound>,
}

impl CabinetScreen {
    pub fn new(size: (f32, f32), data: CabinetData) -> Self {
        let mut s = Self {
            data: CabinetData::default(),
            rect: Rect::new(0.0, 0.0, 0.0, 0.0),
            size,
            pointer: (0.0, 0.0),
            sounds: Vec::new(),
        };
        s.set(data);
        s
    }

    /// 取出并清空本页待播放的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    /// 换上新内容；层数变了窗口跟着变高。
    pub fn set(&mut self, data: CabinetData) {
        let h = HEAD + data.slots.len() as f32 * ROW + PAD;
        self.rect = Rect::new(
            ((self.size.0 - WIDTH) / 2.0).floor().max(0.0),
            ((self.size.1 - h) / 2.0).floor().max(0.0),
            WIDTH,
            h,
        );
        self.data = data;
    }

    pub fn data(&self) -> &CabinetData {
        &self.data
    }

    /// 窗口外框，查询栏据此避开它。
    pub(crate) fn panel_rect(&self) -> Rect {
        self.rect
    }

    /// 第 `slot` 个插槽（自下而上）的行。
    pub fn row_rect(&self, slot: usize) -> Rect {
        let from_top = self.data.slots.len().saturating_sub(slot + 1);
        Rect::new(
            self.rect.x + PAD,
            self.rect.y + HEAD + from_top as f32 * ROW,
            WIDTH - 2.0 * PAD,
            ROW - 3.0,
        )
    }

    fn cell_rect(&self, slot: usize, i: usize) -> Rect {
        let row = self.row_rect(slot);
        // 第 0 格是机器本身，服务器的三个配件靠右排。
        let x = if i == 0 {
            row.x + 2.0
        } else {
            row.right() - (4 - i) as f32 * (CELL + 4.0)
        };
        Rect::new(x, row.y + 1.0, CELL, CELL)
    }

    fn hovered(&self) -> Option<usize> {
        let (x, y) = self.pointer;
        (0..self.data.slots.len()).find(|&i| self.row_rect(i).contains(x, y))
    }

    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        match *ev {
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(UiSound::Back);
                vec![UiAction::Closed]
            }
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                vec![]
            }
            UiEvent::Press { button, .. } if button != Button::Middle => {
                if let Some(slot) = self.hovered() {
                    self.sounds.push(UiSound::Click);
                    vec![UiAction::CabinetClick { slot }]
                } else {
                    Vec::new()
                }
            }
            _ => vec![],
        }
    }

    pub fn draw(&self, items: &ItemRegistry, out: &mut DrawList) {
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        metal_panel(out, self.rect, &crate::i18n::tr("ui.cabinet.title"));
        let total = crate::i18n::tr_args(
            "ui.cabinet.total",
            &[
                ("units", &self.data.units.to_string()),
                ("slots", &self.data.order_slots.to_string()),
                ("power", &self.data.power.to_string()),
            ],
        );
        let head = Rect::new(
            self.rect.x + PAD,
            self.rect.y + 30.0,
            WIDTH - 2.0 * PAD,
            22.0,
        );
        plate(out, head, &total);
        for (slot, parts) in self.data.slots.iter().enumerate() {
            let row = self.row_rect(slot);
            out.fill(row, WELL);
            out.frame(row, STEEL_LIGHT, 1.0);
            let lamp = if parts.is_empty() { STEEL_LIGHT } else { CYAN };
            out.fill(Rect::new(row.x + CELL + 6.0, row.y + 11.0, 4.0, 4.0), lamp);
            // 空槽和定制机只有机器格；服务器另有三个配件格。
            for i in 0..parts.len().max(1) {
                let r = self.cell_rect(slot, i);
                well(out, r, self.hovered() == Some(slot));
                let Some(Some(part)) = parts.get(i) else {
                    continue;
                };
                if (part.item as usize) < items.len() {
                    let color = Color::rgb(items.get(ItemId(part.item)).color);
                    out.item(r.inset(3.0), ItemId(part.item), color);
                }
            }
        }
        self.draw_tip(out);
    }

    fn draw_tip(&self, out: &mut DrawList) {
        let Some(slot) = self.hovered() else {
            return;
        };
        let parts = &self.data.slots[slot];
        let mut lines: Vec<String> = Vec::new();
        if parts.is_empty() {
            lines.push(crate::i18n::tr("ui.cabinet.empty"));
        }
        let kinds = [
            "",
            "ui.cabinet.cpu",
            "ui.cabinet.memory",
            "ui.cabinet.software",
        ];
        for (i, part) in parts.iter().enumerate() {
            match part {
                Some(p) => lines.push(p.name.clone()),
                None => lines.push(format!("{}: —", crate::i18n::tr(kinds[i.min(3)]))),
            }
        }
        lines.push(crate::i18n::tr("ui.cabinet.hint"));
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        let (x, y) = self.pointer;
        tooltip_lines(out, &refs, x, y, self.size);
    }
}
