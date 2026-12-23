use super::*;
use mw_factory_host::{GeneratorWindow, RecipeRow, WindowState};

fn window() -> MachineWindow {
    MachineWindow {
        rev: 1,
        state: WindowState::Idle,
        reason: 0,
        reason_item: String::new(),
        missing: vec![],
        progress: (0, 0),
        energy: 0,
        inputs: vec![],
        outputs: vec![("iron_ingot".into(), 3)],
        generator: None,
        recipes: vec![RecipeRow {
            id: 7,
            inputs: vec![("iron_ore".into(), 1)],
            outputs: vec![("iron_ingot".into(), 1)],
        }],
        choice: Some(7),
        valve: None,
        meter: None,
        outages: None,
        pumped: None,
        faces: 0,
        tanks: Vec::new(),
    }
}

fn hand(key: &str) -> Option<HandStack> {
    Some(HandStack {
        key: key.into(),
        name: key.into(),
        count: 5,
    })
}

fn use_ask(key: &str, wrench: bool, swept: bool) -> Ask {
    Ask::Use {
        hand: hand(key),
        wrench,
        face: Some(2),
        swept,
        upgrade: false,
    }
}

fn sent(reply: QuickReply) -> Vec<(u8, String, u32)> {
    match reply {
        QuickReply::Done { cmds, .. } => cmds
            .into_iter()
            .map(|c| (c.kind, c.item, c.count))
            .collect(),
        QuickReply::Open => panic!("opened a window"),
    }
}

#[test]
fn a_usable_stack_goes_in_and_anything_else_opens_the_window() {
    let w = window();
    let mut copied = None;
    let put = resolve(use_ask("iron_ore", false, false), Some(&w), &mut copied);
    assert_eq!(sent(put), [(Kind::Insert.code(), "iron_ore".into(), 5)]);
    let other = resolve(use_ask("dirt", false, false), Some(&w), &mut copied);
    assert_eq!(other, QuickReply::Open);
    // 扫过的格做不了什么也不弹窗。
    let swept = resolve(use_ask("dirt", false, true), Some(&w), &mut copied);
    assert!(sent(swept).is_empty());
}

#[test]
fn fuel_is_recognised_for_generators() {
    let mut w = window();
    w.generator = Some(GeneratorWindow {
        output: (0, 1),
        free: false,
        fuel: (0, 1),
        fuel_items: vec![("coal".into(), 1)],
    });
    let put = resolve(use_ask("coal", false, false), Some(&w), &mut None);
    assert_eq!(sent(put), [(Kind::Fuel.code(), "coal".into(), 5)]);
}

#[test]
fn an_empty_hand_takes_every_output() {
    let got = resolve(Ask::Take, Some(&window()), &mut None);
    assert_eq!(sent(got), [(Kind::Take.code(), "iron_ingot".into(), 3)]);
    assert!(sent(resolve(Ask::Take, None, &mut None)).is_empty());
}

#[test]
fn copy_then_paste_carries_recipe_and_faces() {
    let mut from = window();
    from.faces = 0b0110;
    let mut copied = None;
    resolve(Ask::Copy, Some(&from), &mut copied);
    assert_eq!(copied, Some((Some(7), 0b0110)));
    let pasted = resolve(use_ask("arrow", true, false), Some(&window()), &mut copied);
    assert_eq!(
        sent(pasted),
        [
            (Kind::Choose.code(), "recipe:7".into(), 1),
            (Kind::Configure.code(), "faces:6".into(), 1),
        ]
    );
    // 做不了那个配方的机器只套各面进出。
    let mut other = window();
    other.recipes[0].id = 9;
    let pasted = resolve(use_ask("arrow", true, false), Some(&other), &mut copied);
    assert_eq!(
        sent(pasted),
        [(Kind::Configure.code(), "faces:6".into(), 1)]
    );
    resolve(Ask::Copy, None, &mut copied);
    assert_eq!(copied, None);
}

#[test]
fn the_wrench_turns_the_clicked_face_only() {
    let mut w = window();
    w.faces = 1 << 4;
    let turned = resolve(use_ask("arrow", true, false), Some(&w), &mut None);
    assert_eq!(
        sent(turned),
        [(Kind::Configure.code(), "faces:32".into(), 1)]
    );
}
