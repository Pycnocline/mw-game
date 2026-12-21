//! 机器窗口的配方按钮：左键循环、右键倒退，当前选择画在按钮上。

use mw_items::{Inventory, PlayerInv};
use mw_ui::machine::{GaugeSpec, MachineModel, MachineSpec, SlotRole, SlotSpec};
use mw_ui::machine_recipe::{RecipeOption, RecipePick};
use mw_ui::slots::Region;
use mw_ui::{Button, Data, DrawList, Screen, Settings, Ui, UiEvent};
mod common;
use common::*;

struct Picky {
    spec: MachineSpec,
    inv: Inventory,
    chosen: Vec<Option<u32>>,
    current: Option<u32>,
}

impl MachineModel for Picky {
    fn spec(&self) -> &MachineSpec {
        &self.spec
    }
    fn inv(&self) -> &Inventory {
        &self.inv
    }
    fn inv_mut(&mut self) -> &mut Inventory {
        &mut self.inv
    }
    fn gauge(&self, _i: usize) -> (u64, u64) {
        (0, 1)
    }
    fn recipes(&self) -> Option<RecipePick> {
        let option = |id: u32| RecipeOption {
            id,
            label: format!("配方{id}"),
            tip: String::new(),
        };
        Some(RecipePick {
            options: vec![option(4), option(8)],
            current: self.current,
        })
    }
    fn choose_recipe(&mut self, choice: Option<u32>) {
        self.chosen.push(choice);
        self.current = choice;
    }
}

#[test]
fn the_recipe_button_cycles_on_left_click_and_goes_back_on_right_click() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(SIZE, Settings::default()), PlayerInv::new());
    let mut m = Picky {
        spec: MachineSpec {
            title: "机器".into(),
            height: 90.0,
            slots: vec![SlotSpec {
                x: 40.0,
                y: 6.0,
                role: SlotRole::Input,
            }],
            gauges: Vec::<GaugeSpec>::new(),
        },
        inv: Inventory::new(1),
        chosen: Vec::new(),
        current: None,
    };
    ui.open_machine(&m, p.inv.len());
    let Screen::Machine(s) = &ui.screen else {
        panic!()
    };
    // 输入格在机器区 (40, 6)，配方按钮在 (130, 58)，宽 92 高 22。
    let slot = s
        .panel
        .slots
        .iter()
        .find(|(_, t)| t.region == Region::Machine && t.index == 0)
        .unwrap()
        .0;
    let (ox, oy) = (slot.x - 40.0, slot.y - 6.0);
    let (bx, by) = (ox + 130.0 + 46.0, oy + 58.0 + 11.0);
    let mut click = |ui: &mut Ui, m: &mut Picky, button| {
        ui.event(&UiEvent::Move { x: bx, y: by }, &d, &mut p, Some(m));
        ui.event(
            &UiEvent::Press {
                button,
                shift: false,
            },
            &d,
            &mut p,
            Some(m),
        );
    };
    click(&mut ui, &mut m, Button::Left);
    click(&mut ui, &mut m, Button::Left);
    click(&mut ui, &mut m, Button::Left);
    click(&mut ui, &mut m, Button::Right);
    assert_eq!(m.chosen, [Some(4), Some(8), None, Some(8)]);
    let mut out = DrawList::default();
    let Screen::Machine(s) = &ui.screen else {
        panic!()
    };
    s.draw(&d, &p, &m, &mut out);
    let text: Vec<_> = out
        .cmds
        .iter()
        .filter_map(|c| match c {
            mw_ui::DrawCmd::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(text.contains(&"配方8"), "{text:?}");
}
