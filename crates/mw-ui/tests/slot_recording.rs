//! 格子面板的操作记录：忠实记下每个区域的点选、快速移动与分配，供宿主翻译成动作。
mod common;

use common::{stack, world};
use mw_items::{Cursor, Inventory, ItemId, ItemRegistry};
use mw_ui::slot_ops::{KIND_CLICK, KIND_PLACE, KIND_QUICK};
use mw_ui::slots::{Containers, Region, SlotPanel, Target};
use mw_ui::{Button, Rect, UiEvent};

struct Two {
    player: Inventory,
    chest: Inventory,
    cursor: Cursor,
}

impl Containers for Two {
    fn parts(&mut self, region: Region) -> Option<(&mut Inventory, &mut Cursor)> {
        match region {
            Region::Player => Some((&mut self.player, &mut self.cursor)),
            Region::Machine => Some((&mut self.chest, &mut self.cursor)),
            _ => None,
        }
    }
    fn cursor(&mut self) -> &mut Cursor {
        &mut self.cursor
    }
    fn allows(&self, _t: Target, _item: ItemId) -> bool {
        true
    }
    fn quick_move(&mut self, reg: &ItemRegistry, t: Target) {
        if t.region == Region::Machine {
            if let Some(s) = self.chest.get(t.index) {
                let rest = self.player.insert(reg, s);
                self.chest.set(t.index, rest);
            }
        }
    }
    fn take_result(&mut self, _reg: &ItemRegistry, _all: bool) {}
}

fn panel() -> SlotPanel {
    let cells = (0..3)
        .map(|i| {
            (
                Rect::new(i as f32 * 20.0, 0.0, 18.0, 18.0),
                Target {
                    region: Region::Machine,
                    index: i,
                },
            )
        })
        .collect();
    SlotPanel::new(cells)
}

fn at(p: &mut SlotPanel, w: &common::World, c: &mut Two, i: usize) {
    let x = i as f32 * 20.0 + 9.0;
    p.event(&UiEvent::Move { x, y: 9.0 }, &w.items, c);
}

#[test]
fn chest_clicks_quick_moves_and_drag_shares_are_recorded() {
    let w = world();
    let mut c = Two {
        player: Inventory::new(36),
        chest: Inventory::new(3),
        cursor: Cursor::default(),
    };
    c.chest.set(0, Some(stack(&w, "dirt", 12)));
    let mut p = panel();
    // 右键点箱格 0：拿起一半，记一条点选。
    at(&mut p, &w, &mut c, 0);
    p.event(
        &UiEvent::Press {
            button: Button::Right,
            shift: false,
        },
        &w.items,
        &mut c,
    );
    p.event(
        &UiEvent::Release {
            button: Button::Right,
        },
        &w.items,
        &mut c,
    );
    assert_eq!(c.cursor.0.map(|s| s.count), Some(6));
    // 光标上有 6 个，左键拖过格 1、2：平均分配，各记一条放下。
    at(&mut p, &w, &mut c, 1);
    p.event(
        &UiEvent::Press {
            button: Button::Left,
            shift: false,
        },
        &w.items,
        &mut c,
    );
    at(&mut p, &w, &mut c, 2);
    p.event(
        &UiEvent::Release {
            button: Button::Left,
        },
        &w.items,
        &mut c,
    );
    // Shift 点箱格 0：记快速移动，件数是点之前格里的件数。
    at(&mut p, &w, &mut c, 0);
    p.event(
        &UiEvent::Press {
            button: Button::Left,
            shift: true,
        },
        &w.items,
        &mut c,
    );
    p.event(
        &UiEvent::Release {
            button: Button::Left,
        },
        &w.items,
        &mut c,
    );
    let ops: Vec<_> = p
        .ops
        .iter()
        .map(|o| (o.region, o.kind, o.slot, o.button, o.count))
        .collect();
    assert_eq!(
        ops,
        [
            (Region::Machine, KIND_CLICK, 0, 1, 0),
            (Region::Machine, KIND_PLACE, 1, 0, 3),
            (Region::Machine, KIND_PLACE, 2, 0, 3),
            (Region::Machine, KIND_QUICK, 0, 0, 6),
        ]
    );
}
