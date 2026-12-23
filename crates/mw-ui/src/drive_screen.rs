//! 磁盘驱动器窗口：左边是总容量读数与竖向容量条，右边是两列四行的磁盘槽。
//!
//! 界面不认识库网。外壳给出每个盘位里的盘（[`DriveDisk`]），点有盘的槽交出
//! [`UiAction::DriveEject`]，点空槽交出 [`UiAction::DriveInsert`]（插哪张由外壳按手持物品决定）；
//! 外壳处理后用 [`DriveScreen::set_disks`] 换上新状态。悬停盘显示已存储量。

use mw_items::{ItemId, ItemRegistry};

use crate::action::UiAction;
use crate::draw::{Color, DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::metal::{grouped, metal_panel, plate, short_count, well};
use crate::theme::*;
use crate::ui_audio::UiSound;
use crate::widgets::tooltip_lines;

/// 盘位里的一张盘。物品盘按件，流体盘按毫升。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriveDisk {
    /// 盘物品的编号，用来画图标。
    pub item: u32,
    pub name: String,
    pub used: u64,
    pub cap: u64,
    pub fluid: bool,
}

const COLS: usize = 2;
const ROWS: usize = 4;
const PITCH: f32 = 44.0;
const CELL: f32 = 40.0;
const LEFT_W: f32 = 150.0;

pub struct DriveScreen {
    disks: Vec<Option<DriveDisk>>,
    rect: Rect,
    size: (f32, f32),
    pointer: (f32, f32),
    sounds: Vec<UiSound>,
}

impl DriveScreen {
    /// 窗口外框，查询栏据此避开它。
    pub(crate) fn panel_rect(&self) -> Rect {
        self.rect
    }

    /// `disks` 按盘位顺序，空位为 `None`；不足八个的补空。
    pub fn new(size: (f32, f32), disks: Vec<Option<DriveDisk>>) -> Self {
        let w = 3.0 * PAD + LEFT_W + COLS as f32 * PITCH - 4.0;
        let h = 58.0 + ROWS as f32 * PITCH - 4.0 + PAD + 4.0;
        let rect = Rect::new(
            ((size.0 - w) / 2.0).floor().max(0.0),
            ((size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        );
        let mut s = Self {
            disks: vec![],
            rect,
            size,
            pointer: (0.0, 0.0),
            sounds: Vec::new(),
        };
        s.set_disks(disks);
        s
    }

    /// 取出并清空本页待播放的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    pub fn set_disks(&mut self, mut disks: Vec<Option<DriveDisk>>) {
        disks.resize(COLS * ROWS, None);
        self.disks = disks;
    }

    pub fn disks(&self) -> &[Option<DriveDisk>] {
        &self.disks
    }

    /// 全部盘的已用与总容量。
    pub fn totals(&self) -> (u64, u64) {
        self.disks
            .iter()
            .flatten()
            .fold((0, 0), |(u, c), d| (u + d.used, c + d.cap))
    }

    /// 第 `i` 个盘位，行优先。
    pub fn slot_rect(&self, i: usize) -> Rect {
        Rect::new(
            self.rect.right() - PAD - COLS as f32 * PITCH + 4.0 + (i % COLS) as f32 * PITCH,
            self.rect.y + 58.0 + (i / COLS) as f32 * PITCH,
            CELL,
            CELL,
        )
    }

    fn bar_rect(&self) -> Rect {
        Rect::new(
            self.rect.x + PAD,
            self.rect.y + 58.0,
            22.0,
            ROWS as f32 * PITCH - 4.0,
        )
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
                let (x, y) = self.pointer;
                match (0..COLS * ROWS).find(|&i| self.slot_rect(i).contains(x, y)) {
                    Some(slot) if self.disks[slot].is_some() => {
                        self.sounds.push(UiSound::Click);
                        vec![UiAction::DriveEject { slot }]
                    }
                    Some(slot) => {
                        self.sounds.push(UiSound::Click);
                        vec![UiAction::DriveInsert { slot }]
                    }
                    None => vec![],
                }
            }
            _ => vec![],
        }
    }

    pub fn draw(&self, items: &ItemRegistry, out: &mut DrawList) {
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        metal_panel(out, self.rect, &crate::i18n::tr("ui.drive.title"));
        let (used, cap) = self.totals();
        let head = Rect::new(self.rect.x + PAD, self.rect.y + 30.0, LEFT_W, 22.0);
        plate(
            out,
            head,
            &format!("{} / {}", short_count(used), short_count(cap)),
        );
        let disks = Rect::new(
            self.slot_rect(0).x,
            self.rect.y + 30.0,
            COLS as f32 * PITCH - 4.0,
            22.0,
        );
        plate(out, disks, &crate::i18n::tr("ui.drive.disks"));
        let bar = self.bar_rect();
        out.fill(bar, WELL);
        out.frame(bar, STEEL_LIGHT, 1.0);
        if cap > 0 {
            let f = (used as f32 / cap as f32).clamp(0.0, 1.0);
            // 空盘也留一条细线，让人看得出读数在工作。
            let h = (bar.h * f).max(2.0);
            let color = if f > 0.9 { WARN } else { CYAN };
            out.fill(
                Rect::new(bar.x + 2.0, bar.bottom() - h - 2.0, bar.w - 4.0, h),
                color,
            );
        }
        for i in 0..COLS * ROWS {
            let r = self.slot_rect(i);
            well(out, r, r.contains(self.pointer.0, self.pointer.1));
            if let Some(d) = &self.disks[i] {
                let icon = r.inset(6.0);
                if (d.item as usize) < items.len() {
                    out.item(
                        icon,
                        ItemId(d.item),
                        Color::rgb(items.get(ItemId(d.item)).color),
                    );
                }
                // 盘底的小条显示这张盘的占用。
                let f = if d.cap == 0 {
                    0.0
                } else {
                    (d.used as f32 / d.cap as f32).clamp(0.0, 1.0)
                };
                out.fill(
                    Rect::new(r.x + 3.0, r.bottom() - 5.0, (r.w - 6.0) * f, 2.0),
                    CYAN,
                );
            }
        }
        self.draw_tip(out);
    }

    fn draw_tip(&self, out: &mut DrawList) {
        let (x, y) = self.pointer;
        let Some(i) = (0..COLS * ROWS).find(|&i| self.slot_rect(i).contains(x, y)) else {
            return;
        };
        match &self.disks[i] {
            Some(d) => {
                let unit = if d.fluid { " mL" } else { "" };
                let stored = crate::i18n::tr_args(
                    "ui.drive.tip.stored",
                    &[
                        ("used", &format!("{}{unit}", grouped(d.used))),
                        ("cap", &format!("{}{unit}", grouped(d.cap))),
                    ],
                );
                let hint = crate::i18n::tr("ui.drive.tip.eject");
                tooltip_lines(out, &[&d.name, &stored, &hint], x, y, self.size);
            }
            None => {
                let t = crate::i18n::tr("ui.drive.empty");
                let hint = crate::i18n::tr("ui.drive.tip.insert");
                tooltip_lines(out, &[&t, &hint], x, y, self.size);
            }
        }
    }
}
