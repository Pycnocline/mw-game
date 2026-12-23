//! 背包窗口里的人物框和装备槽记号：图形用色块拼出，空槽悬停时说明用途。

use mw_items::expand::STRAP_SLOTS;
use mw_items::ItemStack;

use crate::draw::{Color, DrawList, Rect};
use crate::pixel::{sunken, SUNKEN};
use crate::skin::Look;
use crate::slots::{Region, SlotPanel, Target};
use crate::theme::{PANEL_EDGE, SLOT};
use crate::widgets;

/// 浅灰/亮色槽位上使用深色半透明剪影。
const GHOST_LIGHT: Color = Color(0, 0, 0, 70);
/// 深色槽位（原生深青灰与现代暗）上使用浅色半透明剪影。
const GHOST_DARK: Color = Color(255, 255, 255, 64);

/// 凹槽底框里一个戴安全帽的工人。按 38×72 的小格画，每格两个界面单位。
pub(super) fn draw(out: &mut DrawList, frame: Rect) {
    if out.look.palette().is_some() {
        sunken(out, frame, SUNKEN);
    } else {
        out.fill(frame, SLOT);
        out.frame(frame, PANEL_EDGE, 1.0);
    }
    // 列、行、宽、高、颜色。
    const PARTS: [(u8, u8, u8, u8, u32); 15] = [
        (12, 7, 14, 6, 0xe0a63a),
        (10, 13, 18, 2, 0xb8832a),
        (13, 15, 12, 10, 0xc99a73),
        (16, 18, 2, 2, 0x2a2e36),
        (21, 18, 2, 2, 0x2a2e36),
        (10, 26, 18, 20, 0x3f6f9f),
        (16, 26, 6, 8, 0x2f547a),
        (5, 27, 5, 15, 0x35608a),
        (28, 27, 5, 15, 0x35608a),
        (5, 42, 5, 5, 0x6b5138),
        (28, 42, 5, 5, 0x6b5138),
        (10, 46, 8, 17, 0x39404d),
        (20, 46, 8, 17, 0x39404d),
        (9, 63, 9, 4, 0x231d18),
        (20, 63, 9, 4, 0x231d18),
    ];
    let (x, y) = (frame.x, frame.y);
    for (cx, cy, w, h, color) in PARTS {
        let part = Rect::new(
            x + f32::from(cx) * 2.0,
            y + f32::from(cy) * 2.0,
            f32::from(w) * 2.0,
            f32::from(h) * 2.0,
        );
        out.fill(part, Color::rgb(color));
    }
}

/// 下标与 [`mw_items::player_trinkets::TRINKET_KINDS`] 一致。
const TRINKET_HINTS: [&str; 6] = [
    "ui.inv.trinket.head",
    "ui.inv.trinket.necklace",
    "ui.inv.trinket.ring",
    "ui.inv.trinket.ring",
    "ui.inv.trinket.belt",
    "ui.inv.trinket.charm",
];

/// 下标与 [`mw_items::armor::ARMOR_KINDS`] 一致。
const ARMOR_HINTS: [&str; 4] = [
    "ui.inv.armor.head",
    "ui.inv.armor.chest",
    "ui.inv.armor.legs",
    "ui.inv.armor.boots",
];

fn equipment(t: Target) -> Option<&'static str> {
    match t.region {
        Region::Upgrade if t.index < STRAP_SLOTS => Some("ui.inv.strap_slot"),
        Region::Upgrade => Some("ui.inv.core_slot"),
        Region::Back => Some("ui.inv.back"),
        Region::Off => Some("ui.inv.offhand"),
        Region::Trinket => TRINKET_HINTS.get(t.index).copied(),
        Region::Armor => ARMOR_HINTS.get(t.index).copied(),
        _ => None,
    }
}

/// 空装备槽里画淡色轮廓，看得出能放什么。
pub(super) fn draw_marks(
    out: &mut DrawList,
    panel: &SlotPanel,
    stack_at: &dyn Fn(Target) -> Option<ItemStack>,
) {
    let ghost = match out.look {
        Look::Raw | Look::Dark => GHOST_DARK,
        Look::Classic | Look::Light => GHOST_LIGHT,
    };
    for &(r, t) in &panel.slots {
        if equipment(t).is_none() || stack_at(t).is_some() {
            continue;
        }
        let mut mark = |x: f32, y: f32, w: f32, h: f32| {
            out.fill(Rect::new(r.x + x, r.y + y, w, h), ghost);
        };
        match t.region {
            // 背带：斜挎的一条带子和带扣。
            Region::Upgrade if t.index < STRAP_SLOTS => {
                for i in 0..5u8 {
                    let step = f32::from(i) * 4.0;
                    mark(8.0 + step, 24.0 - step, 4.0, 6.0);
                }
                mark(12.0, 10.0, 6.0, 6.0);
                mark(20.0, 24.0, 6.0, 4.0);
            }
            // 增容核：带引脚的芯片。
            Region::Upgrade => {
                mark(12.0, 12.0, 12.0, 12.0);
                for at in [13.0, 19.0] {
                    mark(at, 8.0, 4.0, 4.0);
                    mark(at, 24.0, 4.0, 4.0);
                    mark(8.0, at, 4.0, 4.0);
                    mark(24.0, at, 4.0, 4.0);
                }
            }
            // 饰品：一枚带宝石的环。
            Region::Trinket => {
                mark(14.0, 6.0, 8.0, 6.0);
                mark(12.0, 12.0, 12.0, 4.0);
                mark(8.0, 16.0, 4.0, 10.0);
                mark(24.0, 16.0, 4.0, 10.0);
                mark(12.0, 26.0, 12.0, 4.0);
            }
            // 护甲：头盔、胸甲、护腿、靴子四种剪影。
            Region::Armor => match t.index {
                0 => {
                    mark(10.0, 8.0, 16.0, 10.0);
                    mark(8.0, 12.0, 20.0, 12.0);
                    mark(8.0, 24.0, 6.0, 4.0);
                    mark(22.0, 24.0, 6.0, 4.0);
                }
                1 => {
                    mark(6.0, 8.0, 8.0, 8.0);
                    mark(22.0, 8.0, 8.0, 8.0);
                    mark(10.0, 12.0, 16.0, 16.0);
                }
                2 => {
                    mark(10.0, 8.0, 16.0, 8.0);
                    mark(10.0, 16.0, 6.0, 12.0);
                    mark(20.0, 16.0, 6.0, 12.0);
                }
                _ => {
                    mark(9.0, 10.0, 6.0, 14.0);
                    mark(21.0, 10.0, 6.0, 14.0);
                    mark(7.0, 22.0, 8.0, 6.0);
                    mark(21.0, 22.0, 8.0, 6.0);
                }
            },
            // 收纳包：提手和袋身。
            Region::Back => {
                mark(14.0, 8.0, 8.0, 4.0);
                mark(10.0, 12.0, 16.0, 16.0);
            }
            // 副手：盾形。
            _ => {
                mark(10.0, 8.0, 16.0, 14.0);
                mark(13.0, 22.0, 10.0, 4.0);
                mark(16.0, 26.0, 4.0, 3.0);
            }
        }
    }
}

/// 指针停在空装备槽上时的说明。
pub(super) fn draw_hint(
    out: &mut DrawList,
    panel: &SlotPanel,
    stack_at: &dyn Fn(Target) -> Option<ItemStack>,
    screen: (f32, f32),
) {
    let Some(t) = panel.hit().filter(|&t| stack_at(t).is_none()) else {
        return;
    };
    if let Some(key) = equipment(t) {
        let (x, y) = panel.pointer;
        widgets::tooltip(out, &crate::i18n::tr(key), x, y, screen);
    }
}
