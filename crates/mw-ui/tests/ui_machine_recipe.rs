//! 机器窗口的配方按钮：点开列表，一次点选，当前选择画在按钮上。

use mw_items::{Inventory, PlayerInv};
use mw_ui::machine::{GaugeSpec, MachineModel, MachineSpec, SlotRole, SlotSpec};
use mw_ui::machine_recipe::{RecipeOption, RecipePick};
use mw_ui::slots::Region;
use mw_ui::{Button, Data, DrawList, Key, Screen, Settings, Ui, UiEvent};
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
            inputs: Vec::new(),
            outputs: Vec::new(),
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
fn the_recipe_button_opens_a_list_and_one_click_picks_a_recipe() {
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
    let press = |ui: &mut Ui, m: &mut Picky, p: &mut PlayerInv, at: (f32, f32)| {
        ui.event(&UiEvent::Move { x: at.0, y: at.1 }, &d, p, Some(m));
        let button = Button::Left;
        ui.event(
            &UiEvent::Press {
                button,
                shift: false,
            },
            &d,
            p,
            Some(m),
        );
    };
    let panel = |ui: &Ui, m: &Picky, p: &PlayerInv| {
        let mut out = DrawList::default();
        let Screen::Machine(s) = &ui.screen else {
            panic!()
        };
        s.draw(&d, p, m, &mut out);
        out
    };
    let center = |list: &DrawList, label: &str| {
        list.cmds
            .iter()
            .find_map(|c| match c {
                mw_ui::DrawCmd::Text { x, y, text, .. } if text == label => Some((*x, *y + 6.0)),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing {label}: {:?}", list.texts().collect::<Vec<_>>()))
    };

    // 点按钮打开列表，再点第二条配方：直接选中，不用轮着点。
    press(&mut ui, &mut m, &mut p, (bx, by));
    let list = panel(&ui, &m, &p);
    let second = center(&list, "配方8");
    press(&mut ui, &mut m, &mut p, second);
    assert_eq!(m.chosen, [Some(8)]);
    assert!(panel(&ui, &m, &p).texts().any(|t| t == "配方8"));

    // Esc 只关列表，不关窗口，也不改选择。
    press(&mut ui, &mut m, &mut p, (bx, by));
    ui.event(&UiEvent::Key(Key::Escape), &d, &mut p, Some(&mut m));
    assert!(matches!(ui.screen, Screen::Machine(_)));
    assert!(!panel(&ui, &m, &p).texts().any(|t| t == "配方4"));
    assert_eq!(m.chosen, [Some(8)]);
}
