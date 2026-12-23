//! 端到端 `UiSound` 排空与去重测试：验证各波次子界面经 `Ui::event()` 触发操作时，
//! 音效准确汇总至 `Ui::take_sounds()`、无双响、且 `draw()` 不产生任何音效。

use mw_items::flow::Res;
use mw_items::player::PLAYER_SLOTS;
use mw_items::{Inventory, PlayerInv};
use mw_ui::casting::{CastCell, CastingView};
use mw_ui::lookup_dock::DockMode;
use mw_ui::machine::{MachineModel, MachineSpec, SlotRole, SlotSpec};
use mw_ui::slots::{Region, Target};
use mw_ui::{
    Button, CabinetData, Data, DrawList, Key, PatternStatus, Rect, Screen, Settings, TagChoice,
    TagPalette, TankRow, Ui, UiAction, UiEvent, UiSound,
};

mod common;
use common::*;

struct DummyMachine(MachineSpec, Inventory);
impl MachineModel for DummyMachine {
    fn spec(&self) -> &MachineSpec {
        &self.0
    }
    fn inv(&self) -> &Inventory {
        &self.1
    }
    fn inv_mut(&mut self) -> &mut Inventory {
        &mut self.1
    }
    fn gauge(&self, _index: usize) -> (u64, u64) {
        (0, 1)
    }
    fn sortable(&self) -> bool {
        true
    }
}

fn click_rect(ui: &mut Ui, d: &Data, p: &mut PlayerInv, r: Rect, b: Button) {
    goto(ui, d, p, r);
    press(ui, d, p, b, false);
}
fn esc_back(ui: &mut Ui, d: &Data, p: &mut PlayerInv, label: &str) {
    ui.event(&UiEvent::Key(Key::Escape), d, p, None);
    assert_eq!(ui.take_sounds(), vec![UiSound::Back], "{label}");
}
fn setup(size: (f32, f32)) -> (World, PlayerInv, Ui) {
    (
        world(),
        PlayerInv::new(),
        Ui::new(size, Settings::default()),
    )
}
macro_rules! data_of {
    ($w:expr) => {
        Data {
            items: &$w.items,
            recipes: &$w.recipes,
        }
    };
}

#[test]
fn wave2_menu_and_external_drain_without_double_fire() {
    let (w, mut p, mut ui) = setup(SIZE);
    let d = data_of!(w);

    let acts = ui.event(&UiEvent::Key(Key::Escape), &d, &mut p, None);
    assert_eq!(acts, vec![UiAction::Opened]);
    assert_eq!(ui.take_sounds(), vec![UiSound::Click]);

    let acts = ui.event(&UiEvent::Key(Key::Escape), &d, &mut p, None);
    assert_eq!(acts, vec![UiAction::Closed]);
    assert_eq!(ui.take_sounds(), vec![UiSound::Back], "关闭菜单仅响一次");

    ui.open_external();
    let acts = ui.event(&UiEvent::Key(Key::Escape), &d, &mut p, None);
    assert_eq!(acts, vec![UiAction::Closed]);
    assert_eq!(ui.take_sounds(), vec![UiSound::Back], "External 兜底 Back");
}

#[test]
fn wave2_inv_creative_recipe_quick_drain_and_draw_silent() {
    let (w, mut p, mut ui) = setup((1100.0, 540.0));
    let d = data_of!(w);
    ui.enable_recipes();

    ui.open_inventory(false);
    ui.draw(&d, &p, None, &mut DrawList::default());
    ui.draw_screen(&d, &p, None, &mut DrawList::default());
    assert!(ui.take_sounds().is_empty(), "绘制不得发声");

    let slot0 = slot_rect(&ui, Region::Player, 0);
    click_rect(&mut ui, &d, &mut p, slot0, Button::Middle);
    assert_eq!(ui.take_sounds(), vec![UiSound::Toggle(true)]);
    esc_back(&mut ui, &d, &mut p, "Inventory");

    ui.open_creative(&w.items);
    ui.event(&UiEvent::Key(Key::NextPage), &d, &mut p, None);
    assert_eq!(ui.take_sounds(), vec![UiSound::Tab]);
    esc_back(&mut ui, &d, &mut p, "Creative");

    ui.open_recipes(&d);
    ui.event(&UiEvent::Key(Key::Tab), &d, &mut p, None);
    assert_eq!(ui.take_sounds(), vec![UiSound::Tab]);
    esc_back(&mut ui, &d, &mut p, "Recipes");

    ui.open_palette();
    ui.event(&UiEvent::Key(Key::Down), &d, &mut p, None);
    assert_eq!(ui.take_sounds(), vec![UiSound::Tick]);
    ui.event(&UiEvent::Key(Key::Enter), &d, &mut p, None);
    assert_eq!(ui.take_sounds(), vec![UiSound::Click]);

    ui.open_wheel();
    assert!(ui.release_wheel().contains(&UiAction::Closed));
    assert_eq!(ui.take_sounds(), vec![UiSound::Back]);
}

#[test]
fn dock_recipe_window_and_flow_view_drain_through_ui() {
    let (w, mut p, mut ui) = setup((1100.0, 540.0));
    let d = data_of!(w);
    ui.enable_recipes();
    ui.open_inventory(false);

    let dock_rect = ui.dock_rect().expect("宽屏应显示查询栏");
    goto(&mut ui, &d, &mut p, dock_rect);
    let item = w
        .items
        .id("iron_ingot")
        .or_else(|| w.items.id("stick"))
        .unwrap_or(mw_items::ItemId(0));
    ui.dock_mut().show(item, DockMode::HowToMake);
    ui.event(&UiEvent::Key(Key::Tab), &d, &mut p, None);
    assert_eq!(ui.take_sounds(), vec![UiSound::Click]);
    assert!(ui.flow_open());

    ui.draw_screen(&d, &p, None, &mut DrawList::default());
    assert!(ui.take_sounds().is_empty(), "流程图重绘不得发声");

    esc_back(&mut ui, &d, &mut p, "FlowView");
    assert!(!ui.flow_open());

    ui.open_flow(&d, &Res::Item(item));
    if ui.flow_open() {
        esc_back(&mut ui, &d, &mut p, "FlowView reopen");
    }

    ui.dock_mut().show(item, DockMode::HowToMake);
    esc_back(&mut ui, &d, &mut p, "RecipeWindow");
}

#[test]
fn wave2_factory_screens_drain_and_deduplicate_apply_close() {
    let (w, mut p, mut ui) = setup(SIZE);
    let d = data_of!(w);

    ui.open_vault(Vec::new(), PLAYER_SLOTS);
    let Screen::Vault(s) = &ui.screen else {
        unreachable!()
    };
    let (side0, bag0) = (s.side_rect(0), s.bag_rect(0).unwrap());
    click_rect(&mut ui, &d, &mut p, side0, Button::Left);
    assert_eq!(ui.take_sounds(), vec![UiSound::Tab]);
    click_rect(&mut ui, &d, &mut p, bag0, Button::Middle);
    assert_eq!(ui.take_sounds(), vec![UiSound::Toggle(true)]);
    esc_back(&mut ui, &d, &mut p, "Vault");

    ui.open_order(0);
    let step = match &ui.screen {
        Screen::Order(s) => s.step_rect(0),
        _ => unreachable!(),
    };
    click_rect(&mut ui, &d, &mut p, step, Button::Left);
    assert_eq!(ui.take_sounds(), vec![UiSound::Click]);
    esc_back(&mut ui, &d, &mut p, "Order");

    ui.open_pattern(&w.items, PatternStatus::default());
    let mode = match &ui.screen {
        Screen::Pattern(s) => s.mode_rect(),
        _ => unreachable!(),
    };
    click_rect(&mut ui, &d, &mut p, mode, Button::Left);
    assert_eq!(ui.take_sounds(), vec![UiSound::Tab]);
    esc_back(&mut ui, &d, &mut p, "Pattern");

    ui.open_site("site".into(), vec!["ok".into()], vec!["btn".into()]);
    let btn = match &ui.screen {
        Screen::Site(s) => s.button_rect(0),
        _ => unreachable!(),
    };
    click_rect(&mut ui, &d, &mut p, btn, Button::Left);
    assert_eq!(ui.take_sounds(), vec![UiSound::Click]);
    esc_back(&mut ui, &d, &mut p, "Site");

    let pal = TagPalette {
        icons: 4,
        colors: vec![[200, 60, 60]],
    };
    ui.open_label(TagChoice::default(), pal, 8);
    let acts = ui.event(&UiEvent::Key(Key::Enter), &d, &mut p, None);
    assert!(acts.contains(&UiAction::Closed));
    assert_eq!(ui.take_sounds(), vec![UiSound::Click]);

    ui.open_list("list".into(), Vec::new(), Vec::new(), 4);
    esc_back(&mut ui, &d, &mut p, "List");
    ui.open_form("form".into(), Vec::new(), Vec::new(), false);
    esc_back(&mut ui, &d, &mut p, "Form");
    let row = TankRow {
        label: "w".into(),
        fill: 0.5,
        marked: false,
        color: mw_ui::theme::CYAN,
    };
    ui.open_tank("tank".into(), vec![row], "0".into());
    esc_back(&mut ui, &d, &mut p, "Tank");
    ui.show_frequency(mw_ui::frequency::FrequencyView {
        pos: [0, 0, 0],
        code: 1,
        charge: None,
        paired: false,
        stock: None,
    });
    esc_back(&mut ui, &d, &mut p, "Frequency");
    let cast = CastingView {
        width: 4,
        cells: vec![CastCell::Sand; 16],
        tabs: vec!["a".into()],
        tab: 0,
        tin: "0".into(),
        lines: Vec::new(),
        warn: false,
        learned: false,
        ready: false,
        flow: Vec::new(),
    };
    ui.open_casting(cast);
    esc_back(&mut ui, &d, &mut p, "Casting");
    ui.open_disposal(None, 0);
    esc_back(&mut ui, &d, &mut p, "Disposal");
    ui.open_drive(vec![None; 2]);
    esc_back(&mut ui, &d, &mut p, "Drive");
    ui.open_cabinet(CabinetData::default());
    esc_back(&mut ui, &d, &mut p, "Cabinet");
    ui.open_route("route".into(), &[], 2, Vec::new());
    esc_back(&mut ui, &d, &mut p, "Route");
    ui.open_providers(Vec::new());
    esc_back(&mut ui, &d, &mut p, "Providers");
}

#[test]
fn machine_panel_slot_sounds_and_sort_dedup_drain_through_ui() {
    let (w, mut p, mut ui) = setup(SIZE);
    let d = data_of!(w);
    let spec = MachineSpec {
        title: "test".into(),
        height: 60.0,
        slots: vec![SlotSpec {
            x: 16.0,
            y: 16.0,
            role: SlotRole::Input,
        }],
        gauges: Vec::new(),
    };
    let mut m = DummyMachine(spec, Inventory::new(1));
    ui.open_machine(&m, PLAYER_SLOTS);
    let mid = UiEvent::Press {
        button: Button::Middle,
        shift: false,
    };
    ui.event(&UiEvent::Move { x: 2.0, y: 2.0 }, &d, &mut p, Some(&mut m));
    ui.event(&mid, &d, &mut p, Some(&mut m));
    assert_eq!(ui.take_sounds(), vec![UiSound::Click], "Sort 不得双响");
    let tgt = Target {
        region: Region::Player,
        index: 0,
    };
    let Screen::Machine(s) = &ui.screen else {
        unreachable!()
    };
    let r = s.panel.slots.iter().find(|(_, t)| *t == tgt).unwrap().0;
    let mv = UiEvent::Move {
        x: r.x + 4.0,
        y: r.y + 4.0,
    };
    let left = UiEvent::Press {
        button: Button::Left,
        shift: false,
    };
    ui.event(&mv, &d, &mut p, Some(&mut m));
    ui.event(&left, &d, &mut p, Some(&mut m));
    assert_eq!(ui.take_sounds(), vec![UiSound::Click]);
    ui.event(&UiEvent::Key(Key::Escape), &d, &mut p, Some(&mut m));
    assert_eq!(ui.take_sounds(), vec![UiSound::Back]);
}
