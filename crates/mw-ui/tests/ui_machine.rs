use mw_items::{Inventory, PlayerInv};
use mw_ui::machine::{GaugeKind, GaugeSpec, MachineModel, MachineSpec, SlotRole, SlotSpec};
use mw_ui::slots::{Region, Target};
use mw_ui::{Button, Data, DrawList, Rect, Screen, Settings, Ui, UiEvent};
mod common;
use common::*;

struct Furnace {
    spec: MachineSpec,
    inv: Inventory,
    w: World,
}

impl MachineModel for Furnace {
    fn spec(&self) -> &MachineSpec {
        &self.spec
    }
    fn inv(&self) -> &Inventory {
        &self.inv
    }
    fn inv_mut(&mut self) -> &mut Inventory {
        &mut self.inv
    }
    fn gauge(&self, i: usize) -> (u64, u64) {
        if i == 0 {
            (1500, 3000)
        } else {
            (40, 100)
        }
    }
    fn accepts(&self, slot: usize, item: mw_items::ItemId) -> bool {
        slot != 1 || item == self.w.items.id("coal").unwrap()
    }
}

fn furnace() -> Furnace {
    let slot = |x, y, role| SlotSpec { x, y, role };
    let spec = MachineSpec {
        title: "熔炉".into(),
        height: 80.0,
        slots: vec![
            slot(40.0, 0.0, SlotRole::Input),
            slot(40.0, 44.0, SlotRole::Fuel),
            slot(200.0, 20.0, SlotRole::Output),
        ],
        gauges: vec![
            GaugeSpec {
                rect: Rect::new(100.0, 28.0, 70.0, 10.0),
                kind: GaugeKind::Progress,
                label: "进度".into(),
            },
            GaugeSpec {
                rect: Rect::new(10.0, 0.0, 10.0, 80.0),
                kind: GaugeKind::Energy,
                label: "能量".into(),
            },
        ],
    };
    Furnace {
        spec,
        inv: Inventory::new(3),
        w: world(),
    }
}

#[test]
fn machine_screen_respects_roles_shift_moves_and_draws_gauges() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(SIZE, Settings::default()), PlayerInv::new());
    let mut m = furnace();
    p.inv.set(9, Some(stack(&w, "copper_ore", 5)));
    p.inv.set(10, Some(stack(&w, "coal", 3)));
    p.inv.set(11, Some(stack(&w, "sand", 2)));
    m.inv.set(2, Some(stack(&w, "copper_ingot", 4)));
    ui.open_machine(&m, p.inv.len());
    let Screen::Machine(s) = &ui.screen else {
        panic!()
    };
    let at = |r: Region, i: usize| {
        s.panel
            .slots
            .iter()
            .find(|(_, t)| {
                *t == Target {
                    region: r,
                    index: i,
                }
            })
            .unwrap()
            .0
    };
    let (r9, r10, r11, out) = (
        at(Region::Player, 9),
        at(Region::Player, 10),
        at(Region::Player, 11),
        at(Region::Machine, 2),
    );
    let go = |ui: &mut Ui, p: &mut PlayerInv, m: &mut Furnace, r: Rect, ev: UiEvent| {
        ui.event(
            &UiEvent::Move {
                x: r.x + 5.0,
                y: r.y + 5.0,
            },
            &d,
            p,
            Some(m),
        );
        ui.event(&ev, &d, p, Some(m));
    };
    let shift = UiEvent::Press {
        button: Button::Left,
        shift: true,
    };
    go(&mut ui, &mut p, &mut m, r9, shift);
    go(&mut ui, &mut p, &mut m, r10, shift);
    go(&mut ui, &mut p, &mut m, r11, shift);
    assert_eq!(m.inv.get(0), Some(stack(&w, "copper_ore", 5)));
    assert_eq!(m.inv.get(1), Some(stack(&w, "coal", 3)));
    assert_eq!(p.inv.get(11), None, "无处可放的物品回到快捷栏");
    assert_eq!(p.inv.get(0), Some(stack(&w, "sand", 2)));
    // 输出格不能放入
    p.cursor.0 = Some(stack(&w, "copper_ingot", 1));
    go(
        &mut ui,
        &mut p,
        &mut m,
        out,
        UiEvent::Press {
            button: Button::Left,
            shift: false,
        },
    );
    go(
        &mut ui,
        &mut p,
        &mut m,
        out,
        UiEvent::Release {
            button: Button::Left,
        },
    );
    assert_eq!(m.inv.get(2), None, "同种物品被补进指针，没有放入");
    assert_eq!(p.cursor.0, Some(stack(&w, "copper_ingot", 5)));
    let mut list = DrawList::default();
    ui.draw(&d, &p, Some(&m), &mut list);
    let texts: Vec<&str> = list.texts().collect();
    assert!(texts.contains(&"熔炉") && texts.contains(&"50%"));
}

#[test]
fn machine_window_shows_every_main_slot_of_an_expanded_inventory() {
    let w = world();
    let mut p = PlayerInv::new();
    p.upgrades.set(0, Some(stack(&w, "strap", 1)));
    p.upgrades.set(1, Some(stack(&w, "strap", 1)));
    p.sync(&w.items);
    let cap = p.inv.len();
    assert!(cap > 36, "背带加了格子");
    let mut ui = Ui::new((960.0, 640.0), Settings::default());
    ui.open_machine(&furnace(), cap);
    let Screen::Machine(s) = &ui.screen else {
        panic!()
    };
    let shown = |region| {
        s.panel
            .slots
            .iter()
            .filter(|(_, t)| t.region == region)
            .count()
    };
    assert_eq!(shown(Region::Player), cap, "所有背包格都能点到");
    assert!(
        s.panel.slots.iter().all(|(r, _)| r.bottom() <= 640.0),
        "面板在窗口里"
    );
}

#[test]
fn the_tallest_panel_is_taller_than_the_default_inventory() {
    assert!(mw_ui::tallest_panel() > 300.0);
}

#[test]
fn tagged_cursor_stays_on_full_bag_and_cannot_be_thrown_away() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(SIZE, Settings::default()), PlayerInv::new());
    let mut m = furnace();
    ui.open_machine(&m, p.inv.len());
    let plain = stack(&w, "coal", 1);
    for i in 0..p.inv.len() {
        p.inv.set(i, Some(plain));
    }
    let tagged = w.items.with_entry(plain, "data", Some(vec![0, 1]));
    p.cursor.0 = Some(tagged);
    let close = UiEvent::Key(mw_ui::Key::Escape);
    for e in [
        UiEvent::Move { x: -100., y: -100. },
        UiEvent::Press {
            button: Button::Left,
            shift: false,
        },
        close,
    ] {
        assert!(ui.event(&e, &d, &mut p, Some(&mut m)).is_empty());
        assert_eq!(p.cursor.0, Some(tagged));
        assert!(matches!(ui.screen, Screen::Machine(_)));
    }
    p.inv.set(0, None);
    ui.event(&close, &d, &mut p, Some(&mut m));
    assert_eq!(p.inv.get(0), Some(tagged));
    assert!(p.cursor.0.is_none());
}
