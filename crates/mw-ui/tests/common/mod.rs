#![allow(dead_code)]
use mw_items::{ItemRegistry, ItemStack, PlayerInv, RecipeRegistry};
use mw_sandbox::builtin;
use mw_ui::slots::{Region, Target};
use mw_ui::{Button, Data, Rect, Screen, Ui, UiAction, UiEvent};

pub const SIZE: (f32, f32) = (640.0, 360.0);

pub struct World {
    pub items: ItemRegistry,
    pub recipes: RecipeRegistry,
}

pub fn world() -> World {
    let (items, recipes) = builtin().unwrap();
    World { items, recipes }
}

pub fn stack(w: &World, k: &str, n: u32) -> ItemStack {
    ItemStack::new(w.items.id(k).unwrap(), n)
}

pub fn press(
    ui: &mut Ui,
    d: &Data,
    p: &mut PlayerInv,
    button: Button,
    shift: bool,
) -> Vec<UiAction> {
    ui.event(&UiEvent::Press { button, shift }, d, p, None)
}

pub fn release(ui: &mut Ui, d: &Data, p: &mut PlayerInv, button: Button) {
    ui.event(&UiEvent::Release { button }, d, p, None);
}

pub fn goto(ui: &mut Ui, d: &Data, p: &mut PlayerInv, r: Rect) {
    ui.event(
        &UiEvent::Move {
            x: r.x + r.w / 2.0,
            y: r.y + r.h / 2.0,
        },
        d,
        p,
        None,
    );
}

pub fn slot_rect(ui: &Ui, region: Region, index: usize) -> Rect {
    let Screen::Inventory(s) = &ui.screen else {
        panic!("背包未打开")
    };
    s.panel
        .slots
        .iter()
        .find(|(_, t)| *t == Target { region, index })
        .unwrap()
        .0
}

pub fn click(
    ui: &mut Ui,
    d: &Data,
    p: &mut PlayerInv,
    region: Region,
    index: usize,
    b: Button,
    shift: bool,
) {
    let r = slot_rect(ui, region, index);
    goto(ui, d, p, r);
    press(ui, d, p, b, shift);
    release(ui, d, p, b);
}
