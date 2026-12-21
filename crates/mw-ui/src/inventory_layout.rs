//! 背包界面的布局：随背带和收纳包变化的格子位置。

use mw_items::expand::UPGRADE_SLOTS;
use mw_items::player::{HOTBAR, PLAYER_SLOTS};
use mw_items::player_trinkets::TRINKET_SLOTS;

use crate::draw::Rect;
use crate::slots::{Region, Target};
use crate::theme::*;
use crate::widgets::{grid_rects, grid_width};

/// 一次布局：面板框、所有格子和说明文字。格数随背带和收纳包变化。
pub(crate) struct Layout {
    pub rect: Rect,
    pub slots: Vec<(Rect, Target)>,
    pub arrow: (f32, f32),
    pub labels: Vec<(f32, f32, &'static str)>,
    /// 合成格左侧的“平分”和“清空”按钮。
    pub spread: Rect,
    pub clear: Rect,
}

pub(crate) const PACK_COLS: usize = 6;

pub(crate) fn layout(size: (f32, f32), dim: usize, capacity: usize, pack: usize) -> Layout {
    let step = SLOT_SIZE + SLOT_GAP;
    let main_rows = (capacity.saturating_sub(HOTBAR)).div_ceil(9).max(3);
    let pack_rows = pack.div_ceil(PACK_COLS);
    let left_w = grid_width(9);
    let side_w = grid_width(PACK_COLS);
    let left_h = 28.0 + dim as f32 * step + 14.0 + main_rows as f32 * step + 8.0 + SLOT_SIZE;
    let side_h = 28.0 + 16.0 + step + 16.0 + step + 16.0 + step + 4.0 + pack_rows as f32 * step;
    let w = left_w + 16.0 + side_w + 2.0 * PAD;
    let h = left_h.max(side_h) + PAD + 4.0;
    let rect = Rect::new(
        ((size.0 - w) / 2.0).floor().max(0.0),
        ((size.1 - h) / 2.0).floor().max(0.0),
        w,
        h,
    );
    let (x, craft_y) = (rect.x + PAD, rect.y + 28.0);
    let main_y = craft_y + dim as f32 * step + 14.0;
    let mut slots = Vec::new();
    let target = |region, index| Target { region, index };
    for (i, r) in grid_rects(x, main_y, 9, main_rows).into_iter().enumerate() {
        if HOTBAR + i < capacity {
            slots.push((r, target(Region::Player, HOTBAR + i)));
        }
    }
    let hot_y = main_y + main_rows as f32 * step + 8.0;
    for (i, r) in grid_rects(x, hot_y, 9, 1).into_iter().enumerate() {
        slots.push((r, target(Region::Player, i)));
    }
    let craft_x = x + 2.0 * step;
    for (i, r) in grid_rects(craft_x, craft_y, dim, dim)
        .into_iter()
        .enumerate()
    {
        // 格号按玩家状态里行宽 3 的合成格排。
        slots.push((r, target(Region::Grid, (i / dim) * 3 + i % dim)));
    }
    let bw = 2.0 * step - 6.0;
    let spread = Rect::new(x, craft_y, bw, 20.0);
    let clear = Rect::new(x, craft_y + 24.0, bw, 20.0);
    let result_x = craft_x + dim as f32 * step + 2.0 * step;
    let result_y = craft_y + (dim as f32 * step - SLOT_SIZE) / 2.0;
    slots.push((
        Rect::new(result_x, result_y, SLOT_SIZE, SLOT_SIZE),
        target(Region::Result, 0),
    ));
    let sx = x + left_w + 16.0;
    let mut y = rect.y + 28.0;
    let mut labels = vec![(sx, y - 2.0, "ui.inv.upgrades")];
    y += 16.0;
    for (i, r) in grid_rects(sx, y, UPGRADE_SLOTS, 1).into_iter().enumerate() {
        slots.push((r, target(Region::Upgrade, i)));
    }
    y += step + 8.0;
    labels.push((sx, y - 2.0, "ui.inv.back"));
    labels.push((sx + 3.0 * step, y - 2.0, "ui.inv.offhand"));
    y += 16.0;
    slots.push((
        Rect::new(sx, y, SLOT_SIZE, SLOT_SIZE),
        target(Region::Back, 0),
    ));
    slots.push((
        Rect::new(sx + 3.0 * step, y, SLOT_SIZE, SLOT_SIZE),
        target(Region::Off, 0),
    ));
    y += step + 8.0;
    labels.push((sx, y - 2.0, "ui.inv.trinkets"));
    y += 16.0;
    for (i, r) in grid_rects(sx, y, TRINKET_SLOTS, 1).into_iter().enumerate() {
        slots.push((r, target(Region::Trinket, i)));
    }
    y += step + 4.0;
    for (i, r) in grid_rects(sx, y, PACK_COLS, pack_rows)
        .into_iter()
        .enumerate()
    {
        if i < pack {
            slots.push((r, target(Region::Pack, i)));
        }
    }
    Layout {
        rect,
        slots,
        arrow: (result_x - step * 1.5, craft_y + step * 0.5 + 4.0),
        labels,
        spread,
        clear,
    }
}

/// 背包扩到最大时，最高的那个界面（背包或机器窗口）的高度。
/// 外壳窗口比它矮时应缩小界面，免得面板超出屏幕。
pub fn tallest_panel() -> f32 {
    let inventory = layout((0.0, 0.0), 3, PLAYER_SLOTS + 3 * 9, 36).rect.h;
    inventory.max(machine_height(140.0, PLAYER_SLOTS + 3 * 9))
}

/// 背包扩到最大时，最宽的那个界面的宽度。
pub fn widest_panel() -> f32 {
    layout((0.0, 0.0), 3, PLAYER_SLOTS + 3 * 9, 36).rect.w
}

/// 机器窗口里主背包的行数，至少三行。
pub(crate) fn main_rows(capacity: usize) -> usize {
    capacity.saturating_sub(HOTBAR).div_ceil(9).max(3)
}

/// 机器窗口的总高度：机器区加主背包加快捷栏。
pub(crate) fn machine_height(machine_area: f32, capacity: usize) -> f32 {
    let step = SLOT_SIZE + SLOT_GAP;
    28.0 + machine_area + 14.0 + main_rows(capacity) as f32 * step + 8.0 + SLOT_SIZE + PAD + 4.0
}
