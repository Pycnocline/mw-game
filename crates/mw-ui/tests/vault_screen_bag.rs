use mw_items::{ItemRegistry, ItemStack, PlayerInv};
use mw_ui::{Button, Key, Rect, UiAction, UiEvent, VaultRow, VaultScreen};

fn rows() -> Vec<VaultRow> {
    vec![VaultRow {
        key: 0,
        fluid: false,
        name: "石头".into(),
        count: 5,
        craftable: false,
    }]
}

fn screen() -> VaultScreen {
    VaultScreen::new((800.0, 600.0), rows(), PlayerInv::new().inv.len())
}

fn registry() -> ItemRegistry {
    ItemRegistry::from_json(
        r#"{"items":[{"key":"stone","name":"石头","color":8421504,"category":"block"}]}"#,
    )
    .unwrap()
}

fn send(s: &mut VaultScreen, p: &mut PlayerInv, r: Rect, e: UiEvent) -> Vec<UiAction> {
    let items = registry();
    let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    s.event(&UiEvent::Move { x, y }, &items, p);
    s.event(&e, &items, p)
}

fn press(button: Button, shift: bool) -> UiEvent {
    UiEvent::Press { button, shift }
}

#[test]
fn bag_slots_pick_up_deposit_and_shift_store() {
    let mut s = screen();
    let mut p = PlayerInv::new();
    let stack = ItemStack::new(mw_items::ItemId(0), 12);
    p.inv.set(20, Some(stack));
    let slot = s.bag_rect(20).unwrap();
    assert!(s.bag_rect(0).unwrap().y > slot.y, "快捷栏在主背包下面");
    // Shift 点整堆存，界面自己不动背包。
    assert_eq!(
        send(&mut s, &mut p, slot, press(Button::Left, true)),
        vec![UiAction::VaultPut { slot: 20 }]
    );
    assert_eq!(p.inv.get(20), Some(stack));
    // 点一下拿起来，再点网格存进去；右键只存一件。
    send(&mut s, &mut p, slot, press(Button::Left, false));
    assert_eq!(p.cursor.0, Some(stack));
    let grid = s.cell_rect(5);
    assert_eq!(
        send(&mut s, &mut p, grid, press(Button::Right, false)),
        vec![UiAction::VaultPutCursor { one: true }]
    );
    assert_eq!(
        send(&mut s, &mut p, grid, press(Button::Left, false)),
        vec![UiAction::VaultPutCursor { one: false }]
    );
    // 拿着东西点合成格只记种类。
    let craft = s.craft_cell_rect(0);
    send(&mut s, &mut p, craft, press(Button::Left, false));
    assert_eq!(s.pattern()[0], Some(0));
    assert_eq!(p.cursor.0, Some(stack));
    // 关窗时光标上的退回背包。
    let items = registry();
    let a = s.event(&UiEvent::Key(Key::Escape), &items, &mut p);
    assert_eq!(a.last(), Some(&UiAction::Closed));
    assert_eq!(p.cursor.0, None);
}

#[test]
fn dragging_a_bag_stack_onto_the_grid_stores_it() {
    let mut s = screen();
    let mut p = PlayerInv::new();
    p.inv.set(3, Some(ItemStack::new(mw_items::ItemId(0), 7)));
    let (slot, grid) = (s.bag_rect(3).unwrap(), s.cell_rect(10));
    send(&mut s, &mut p, slot, press(Button::Left, false));
    let release = UiEvent::Release {
        button: Button::Left,
    };
    assert_eq!(
        send(&mut s, &mut p, grid, release),
        vec![UiAction::VaultPutCursor { one: false }]
    );
}

#[test]
fn short_screens_show_fewer_network_rows() {
    let n = PlayerInv::new().inv.len();
    let tall = VaultScreen::new((800.0, 700.0), rows(), n);
    let short = VaultScreen::new((800.0, 450.0), rows(), n);
    assert_eq!(tall.visible_rows(), 5);
    assert!((2..5).contains(&short.visible_rows()));
}
