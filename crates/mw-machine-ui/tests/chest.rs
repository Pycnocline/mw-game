use mw_items::{ItemId, ItemStack};
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::Stack;
use mw_machine_ui::chest::ChestAdapter;
use mw_ui::machine::MachineModel;

#[test]
fn chest_is_laid_out_edited_and_written_back() {
    let mut chest = Chest::new(27, 64);
    chest.give(Stack { item: 4, count: 30 });
    let mut a = ChestAdapter::new(&mut chest, "箱子");
    assert_eq!(a.spec().slots.len(), 27);
    assert_eq!(a.inv().get(0), Some(ItemStack::new(ItemId(4), 30)));
    a.inv_mut().set(0, Some(ItemStack::new(ItemId(4), 25)));
    a.inv_mut().set(5, Some(ItemStack::new(ItemId(7), 2)));
    assert!(a.finish().is_empty());
    assert_eq!((chest.count_of(4), chest.count_of(7)), (25, 2));
    assert_eq!(
        chest.slots()[5],
        Some(Stack { item: 7, count: 2 }),
        "留在原来的格子"
    );
}

#[test]
fn what_the_chest_cannot_hold_goes_back_to_the_player() {
    let mut chest = Chest::new(27, 64);
    let mut a = ChestAdapter::new(&mut chest, "箱子");
    a.inv_mut().set(1, Some(ItemStack::new(ItemId(4), 100)));
    let refund = a.finish();
    assert_eq!(refund, vec![ItemStack::new(ItemId(4), 36)]);
    assert_eq!(chest.count_of(4), 64);
}

#[test]
fn the_sort_button_merges_and_orders_the_chest() {
    use mw_items::PlayerInv;
    use mw_sandbox::builtin;
    use mw_ui::{Button, Data, DrawCmd, DrawList, Settings, Ui, UiEvent};
    let (items, recipes) = builtin().unwrap();
    let d = Data {
        items: &items,
        recipes: &recipes,
    };
    let (stone, coal) = (items.id("stone").unwrap().0, items.id("coal").unwrap().0);
    let mut chest = Chest::new(27, 64);
    chest.set_slot(
        3,
        Some(Stack {
            item: coal,
            count: 5,
        }),
    );
    chest.set_slot(
        9,
        Some(Stack {
            item: stone,
            count: 10,
        }),
    );
    chest.set_slot(
        20,
        Some(Stack {
            item: coal,
            count: 7,
        }),
    );
    let mut a = ChestAdapter::new(&mut chest, "箱子");
    let (mut ui, mut p) = (
        Ui::new((960.0, 640.0), Settings::default()),
        PlayerInv::new(),
    );
    ui.open_machine(&a, p.inv.len());
    let mut list = DrawList::default();
    ui.draw(&d, &p, Some(&a), &mut list);
    let (x, y) = list
        .cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::Text { x, y, text, .. } if text == "整理" => Some((*x, *y + 6.0)),
            _ => None,
        })
        .expect("箱子窗口有整理按钮");
    ui.event(&UiEvent::Move { x, y }, &d, &mut p, Some(&mut a));
    ui.event(
        &UiEvent::Press {
            button: Button::Left,
            shift: false,
        },
        &d,
        &mut p,
        Some(&mut a),
    );
    assert!(a.finish().is_empty());
    assert_eq!(
        chest.slots()[0],
        Some(Stack {
            item: stone,
            count: 10
        })
    );
    assert_eq!(
        chest.slots()[1],
        Some(Stack {
            item: coal,
            count: 12
        }),
        "同种合并"
    );
    assert_eq!(chest.slots()[2], None);
}
