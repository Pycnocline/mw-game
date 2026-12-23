//! 背包界面的布局：随背带和收纳包变化的格子位置。

use mw_items::armor::ARMOR_SLOTS;
use mw_items::expand::UPGRADE_SLOTS;
use mw_items::player::{HOTBAR, PLAYER_SLOTS};
use mw_items::player_trinkets::TRINKET_SLOTS;

use crate::draw::Rect;
use crate::slots::{Region, Target};
use crate::theme::*;

/// 一次布局：面板框、所有格子和说明文字。格数随背带和收纳包变化。
pub(crate) struct Layout {
    /// 窗口连同收纳包小窗的外框，查询栏据此避开。
    pub rect: Rect,
    /// 主窗口。
    pub window: Rect,
    /// 紧贴主窗口左侧的饰品小窗，只在随身界面有。
    pub trinket_box: Option<Rect>,
    /// 紧贴主窗口左侧、位于饰品小窗右边的护甲小窗，只在随身界面有。
    pub armor_box: Option<Rect>,
    /// 挂在最左侧的收纳包小窗。
    pub pack_box: Option<Rect>,
    /// 随身界面里的人物框。
    pub figure: Option<Rect>,
    pub slots: Vec<(Rect, Target)>,
    pub arrow: (f32, f32),
    pub labels: Vec<(f32, f32, &'static str)>,
}

pub(crate) const PACK_COLS: usize = 4;
/// 背包窗口里相邻格子紧贴，格距就是格宽。
const STEP: f32 = SLOT_SIZE;
/// 合成与装备区的高度：正好是四个装备格。
const TOP: f32 = 4.0 * STEP;
const HEAD: f32 = 28.0;
/// 主窗口与收纳包小窗的间距。
const BOX_GAP: f32 = 6.0;

fn tight_grid(x: f32, y: f32, cols: usize, count: usize) -> impl Iterator<Item = Rect> {
    (0..count).map(move |i| {
        Rect::new(
            x + (i % cols) as f32 * STEP,
            y + (i / cols) as f32 * STEP,
            SLOT_SIZE,
            SLOT_SIZE,
        )
    })
}

fn slot(x: f32, y: f32) -> Rect {
    Rect::new(x, y, SLOT_SIZE, SLOT_SIZE)
}

pub(crate) fn layout(size: (f32, f32), dim: usize, capacity: usize, pack: usize) -> Layout {
    let main_rows = main_rows(capacity);
    let width = 9.0 * STEP + 2.0 * PAD;
    let height = HEAD + TOP + 10.0 + main_rows as f32 * STEP + 8.0 + STEP + PAD + 4.0;
    let pack_w = PACK_COLS as f32 * STEP + 2.0 * PAD;
    let pack_h = HEAD + pack.div_ceil(PACK_COLS) as f32 * STEP + PAD;
    // 随身界面照着常见的生存背包排，装备和饰品只在这里出现。
    let personal = dim == 2;
    let trinket_w = STEP + 2.0 * PAD;
    let trinket_h = HEAD + TRINKET_SLOTS as f32 * STEP + PAD;
    let armor_w = STEP + 2.0 * PAD;
    let armor_h = HEAD + ARMOR_SLOTS as f32 * STEP + PAD;
    let trinket_side = if personal { trinket_w + BOX_GAP } else { 0.0 };
    let armor_side = if personal { armor_w + BOX_GAP } else { 0.0 };
    let pack_side = if pack > 0 { pack_w + BOX_GAP } else { 0.0 };
    let side = pack_side + trinket_side + armor_side;
    let outer_h = height.max(if pack > 0 { pack_h } else { 0.0 });
    let rect = Rect::new(
        ((size.0 - width - side) / 2.0).floor().max(0.0),
        ((size.1 - outer_h) / 2.0).floor().max(0.0),
        width + side,
        outer_h,
    );
    let window = Rect::new(rect.x + side, rect.y, width, height);
    let pack_box = (pack > 0).then(|| Rect::new(rect.x, rect.y, pack_w, pack_h));
    let trinket_box = personal.then(|| Rect::new(rect.x + pack_side, rect.y, trinket_w, trinket_h));
    let armor_box =
        personal.then(|| Rect::new(rect.x + pack_side + trinket_side, rect.y, armor_w, armor_h));
    let (x, top) = (window.x + PAD, window.y + HEAD);
    let target = |region, index| Target { region, index };
    let mut slots = Vec::new();

    let main_y = top + TOP + 10.0;
    for (i, r) in tight_grid(x, main_y, 9, main_rows * 9).enumerate() {
        if HOTBAR + i < capacity {
            slots.push((r, target(Region::Player, HOTBAR + i)));
        }
    }
    let hot_y = main_y + main_rows as f32 * STEP + 8.0;
    for (i, r) in tight_grid(x, hot_y, 9, 9).enumerate() {
        slots.push((r, target(Region::Player, i)));
    }

    // 装备一列、人物框、副手在框的右下、合成在右侧；工作台界面只放合成。
    let (grid_x, grid_y) = if personal {
        (x + 166.0, top + 24.0)
    } else {
        (x + 66.0, top + 18.0)
    };
    for (i, r) in tight_grid(grid_x, grid_y, dim, dim * dim).enumerate() {
        // 格号按玩家状态里行宽 3 的合成格排。
        slots.push((r, target(Region::Grid, (i / dim) * 3 + i % dim)));
    }
    let grid_side = dim as f32 * STEP;
    let result_x = grid_x + grid_side + if personal { 46.0 } else { 58.0 };
    let result_y = grid_y + (grid_side - SLOT_SIZE) / 2.0;
    slots.push((slot(result_x, result_y), target(Region::Result, 0)));
    let arrow = (
        (grid_x + grid_side + result_x) / 2.0,
        result_y + SLOT_SIZE / 2.0 - 9.0,
    );

    let mut labels = Vec::new();
    let figure;
    if personal {
        // 左列三个背带槽和一个增容核槽，第二个增容核、背部、副手在人物框右侧。
        for i in 0..UPGRADE_SLOTS - 1 {
            slots.push((slot(x, top + i as f32 * STEP), target(Region::Upgrade, i)));
        }
        let right = x + 116.0;
        slots.push((slot(right, top), target(Region::Upgrade, UPGRADE_SLOTS - 1)));
        slots.push((slot(right, top + STEP), target(Region::Back, 0)));
        slots.push((slot(right, top + 3.0 * STEP), target(Region::Off, 0)));
        figure = Some(Rect::new(x + STEP + 2.0, top, 76.0, TOP));
        labels.push((grid_x, top + 4.0, "ui.lookup.crafting"));
    } else {
        figure = None;
    }

    if let Some(b) = trinket_box {
        for (i, r) in tight_grid(b.x + PAD, b.y + HEAD, 1, TRINKET_SLOTS).enumerate() {
            slots.push((r, target(Region::Trinket, i)));
        }
    }
    if let Some(b) = armor_box {
        for (i, r) in tight_grid(b.x + PAD, b.y + HEAD, 1, ARMOR_SLOTS).enumerate() {
            slots.push((r, target(Region::Armor, i)));
        }
    }
    if let Some(b) = pack_box {
        for (i, r) in tight_grid(b.x + PAD, b.y + HEAD, PACK_COLS, pack).enumerate() {
            slots.push((r, target(Region::Pack, i)));
        }
    }
    Layout {
        rect,
        window,
        pack_box,
        trinket_box,
        armor_box,
        figure,
        slots,
        arrow,
        labels,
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
    layout((0.0, 0.0), 3, PLAYER_SLOTS + 3 * 9, 36)
        .rect
        .w
        .max(layout((0.0, 0.0), 2, PLAYER_SLOTS + 3 * 9, 36).rect.w)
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
