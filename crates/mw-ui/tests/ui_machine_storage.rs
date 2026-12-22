//! 存放类窗口的“全部存入”和“存同类”。

use mw_items::{Inventory, PlayerInv};
use mw_ui::machine::{MachineModel, MachineSpec, SlotRole, SlotSpec};
use mw_ui::slots::{Region, Target};
use mw_ui::{Button, Data, Screen, Settings, Ui, UiEvent};
mod common;
use common::*;

struct Chest {
    spec: MachineSpec,
    inv: Inventory,
}

impl MachineModel for Chest {
    fn spec(&self) -> &MachineSpec {
        &self.spec
    }
    fn inv(&self) -> &Inventory {
        &self.inv
    }
    fn inv_mut(&mut self) -> &mut Inventory {
        &mut self.inv
    }
    fn gauge(&self, _: usize) -> (u64, u64) {
        (0, 1)
    }
    fn sortable(&self) -> bool {
        true
    }
}

#[test]
fn storage_window_stores_matching_kinds_or_everything_but_locked() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let slot = |i: usize| SlotSpec {
        x: i as f32 * 39.0,
        y: 0.0,
        role: SlotRole::Input,
    };
    let mut m = Chest {
        spec: MachineSpec {
            title: "箱子".into(),
            height: 39.0,
            slots: (0..9).map(slot).collect(),
            gauges: Vec::new(),
        },
        inv: Inventory::new(9),
    };
    m.inv.set(0, Some(stack(&w, "coal", 1)));
    let mut p = PlayerInv::new();
    p.inv.set(0, Some(stack(&w, "coal", 7)));
    p.inv.set(9, Some(stack(&w, "coal", 3)));
    p.inv.set(10, Some(stack(&w, "sand", 2)));
    p.inv.set(11, Some(stack(&w, "copper_ore", 5)));
    p.toggle_lock(11);
    let mut ui = Ui::new(SIZE, Settings::default());
    ui.open_machine(&m, p.inv.len());
    // 两个按钮在标题栏“整理”左边。
    let (sort_x, y) = {
        let Screen::Machine(s) = &ui.screen else {
            panic!()
        };
        let slot = |r: Region, i: usize| {
            let t = Target {
                region: r,
                index: i,
            };
            s.panel.slots.iter().find(|(_, x)| *x == t).unwrap().0
        };
        let top = slot(Region::Machine, 0).y - 14.0;
        (slot(Region::Player, 8).right() - 52.0, top)
    };
    let press = |ui: &mut Ui, x: f32, p: &mut PlayerInv, m: &mut Chest| {
        ui.event(&UiEvent::Move { x, y }, &d, p, Some(m));
        let down = UiEvent::Press {
            button: Button::Left,
            shift: false,
        };
        ui.event(&down, &d, p, Some(m));
    };
    let count = |m: &Chest, key: &str| {
        let id = w.items.id(key).unwrap();
        m.inv.count(id)
    };
    // 存同类：只有煤进箱子，快捷栏不动。
    press(&mut ui, sort_x - 136.0 + 32.0, &mut p, &mut m);
    assert_eq!((count(&m, "coal"), count(&m, "sand")), (4, 0));
    assert_eq!(p.inv.get(0), Some(stack(&w, "coal", 7)));
    // 全部存入：锁定格留着。
    press(&mut ui, sort_x - 68.0 + 32.0, &mut p, &mut m);
    assert_eq!(count(&m, "sand"), 2);
    assert_eq!(p.inv.get(11), Some(stack(&w, "copper_ore", 5)));
}
