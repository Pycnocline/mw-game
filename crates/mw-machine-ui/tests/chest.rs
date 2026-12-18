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
