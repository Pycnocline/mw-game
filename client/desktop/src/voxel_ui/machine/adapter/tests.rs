//! 联机机器窗口适配：服务端的配方列表变成配方按钮，点击记成选择。

use super::*;
use mw_play::{default_items, RecipeRow};

fn window(state: WindowState) -> MachineWindow {
    MachineWindow {
        rev: 1,
        state,
        reason: 0,
        reason_item: String::new(),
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
