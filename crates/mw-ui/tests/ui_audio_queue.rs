//! `Ui::take_sounds` 队列语义测试：单次取出清空、重绘不发声、开合各发声一次。

use mw_items::PlayerInv;
use mw_ui::{Data, DrawList, Key, Settings, Ui, UiAction, UiEvent, UiSound};
mod common;
use common::*;

#[test]
fn open_redraw_and_close_emit_exact_ui_sounds() {
    let w = world();
    let data = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let mut player = PlayerInv::new();
    let mut ui = Ui::new(SIZE, Settings::default());

    assert!(ui.take_sounds().is_empty());

    let actions = ui.event(&UiEvent::Key(Key::Inventory), &data, &mut player, None);
    assert_eq!(actions, vec![UiAction::Opened]);
    assert_eq!(ui.take_sounds(), vec![UiSound::Click]);
    assert!(ui.take_sounds().is_empty(), "取出后应清空队列");

    let mut out = DrawList::default();
    ui.draw(&data, &player, None, &mut out);
    ui.draw(&data, &player, None, &mut out);
    assert!(ui.take_sounds().is_empty(), "重绘不应产生音效");

    let actions = ui.event(&UiEvent::Key(Key::Escape), &data, &mut player, None);
    assert_eq!(actions, vec![UiAction::Closed]);
    assert_eq!(ui.take_sounds(), vec![UiSound::Back]);
    assert!(ui.take_sounds().is_empty());

    let actions = ui.event(&UiEvent::Key(Key::Escape), &data, &mut player, None);
    assert_eq!(actions, vec![UiAction::Opened]);
    assert_eq!(ui.take_sounds(), vec![UiSound::Click]);

    let actions = ui.event(&UiEvent::Key(Key::Escape), &data, &mut player, None);
    assert_eq!(actions, vec![UiAction::Closed]);
    assert_eq!(ui.take_sounds(), vec![UiSound::Back]);
}
