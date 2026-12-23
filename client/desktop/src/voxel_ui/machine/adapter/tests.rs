//! 联机机器窗口适配：服务端的配方列表变成配方按钮，点击记成选择。

use super::*;
use mw_play::{default_items, RecipeRow};

fn window(state: WindowState) -> MachineWindow {
    MachineWindow {
        rev: 1,
        state,
        reason: 0,
        reason_item: String::new(),
        missing: Vec::new(),
        progress: (0, 0),
        energy: 0,
        inputs: vec![],
        outputs: vec![],
        generator: None,
        recipes: vec![
            RecipeRow {
                id: 7,
                inputs: vec![("iron_ingot".into(), 2)],
                outputs: vec![("gear".into(), 1)],
            },
            RecipeRow {
                id: 9,
                inputs: vec![("no_such_item".into(), 1)],
                outputs: vec![("gear".into(), 1)],
            },
        ],
        choice: Some(7),
        valve: None,
        meter: None,
        outages: None,
        pumped: None,
        faces: 0,
        tanks: Vec::new(),
    }
}

#[test]
fn recipes_become_a_button_and_a_click_is_remembered() {
    let (items, _) = default_items().unwrap();
    let mut a = Adapter::new(&items, &window(WindowState::Idle), "装配机");
    let pick = a.recipes().expect("有配方就有按钮");
    assert_eq!(pick.options.len(), 1, "含未知物品的配方不列出");
    assert_eq!(pick.options[0].id, 7);
    assert_eq!(pick.current, Some(7));
    assert_eq!(a.chosen, None);
    a.choose_recipe(None);
    assert_eq!(a.chosen, Some(None));
    assert_eq!(a.recipes().unwrap().current, None, "点过之后按钮显示新选择");
}

#[test]
fn generators_have_no_recipe_button() {
    let (items, _) = default_items().unwrap();
    let mut w = window(WindowState::Running);
    w.generator = Some(mw_play::GeneratorWindow {
        output: (0, 10),
        free: false,
        fuel: (0, 100),
        fuel_items: vec![("coal".into(), 4000)],
    });
    assert!(Adapter::new(&items, &w, "发电机").recipes().is_none());
}

#[test]
fn taking_from_slots_becomes_withdraw_and_take_and_placing_becomes_put() {
    let (items, _) = default_items().unwrap();
    let (ingot, gear, coal) = (
        items.id("iron_ingot").unwrap(),
        items.id("gear").unwrap(),
        items.id("coal").unwrap(),
    );
    let mut w = window(WindowState::Idle);
    w.inputs = vec![("iron_ingot".into(), 3)];
    w.outputs = vec![("gear".into(), 2)];
    let mut a = Adapter::new(&items, &w, "装配机");
    let none = a.deltas();
    assert!(none.put.is_empty() && none.took.is_empty() && none.withdrawn.is_empty());
    // 输入格 0 取走 2 个铁锭，输出格全取走，输入格 1 放进 5 个煤。
    a.slots.set(0, Some(mw_items::ItemStack::new(ingot, 1)));
    a.slots.set(IN_SLOTS, None);
    a.slots.set(1, Some(mw_items::ItemStack::new(coal, 5)));
    let d = a.deltas();
    assert_eq!(d.withdrawn, [(ingot.0, 2)]);
    assert_eq!(d.took, [(gear.0, 2)]);
    assert_eq!(d.put, [(coal.0, 5)]);
}
