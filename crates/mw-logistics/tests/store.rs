use mw_logistics::store::{Chest, ItemStore, Tank};
use mw_logistics::{Blocked, Stack};

#[test]
fn chest_tops_up_then_uses_empty_slots_and_reports_leftover() {
    let mut c = Chest::new(2, 10);
    assert_eq!(c.give(Stack { item: 1, count: 6 }), 6);
    assert_eq!(c.give(Stack { item: 2, count: 3 }), 3);
    // Slot 0 has room for 4 more iron, slot 1 holds other things.
    assert_eq!(c.space_for(1), 4);
    assert_eq!(c.give(Stack { item: 1, count: 9 }), 4);
    assert_eq!(c.total(), 13);
}

#[test]
fn chest_take_follows_slot_order_and_filter() {
    let mut c = Chest::new(3, 10);
    c.give(Stack { item: 1, count: 5 });
    c.give(Stack { item: 2, count: 5 });
    assert_eq!(c.peek(&|i| i == 2), Some(Stack { item: 2, count: 5 }));
    assert_eq!(c.take(3, &|i| i == 2), Some(Stack { item: 2, count: 3 }));
    assert_eq!(c.take(99, &|_| true), Some(Stack { item: 1, count: 5 }));
    assert_eq!(c.take(1, &|i| i == 9), None);
}

#[test]
fn tank_refuses_mixing_and_forgets_fluid_when_empty() {
    let mut t = Tank::new(1_000);
    assert_eq!(t.fill(7, 600), Ok(600));
    assert_eq!(t.fill(8, 10), Err(Blocked::FluidMismatch));
    assert_eq!(t.fill(7, 600), Ok(400));
    assert_eq!(t.drain(1_500), Some((7, 1_000)));
    assert_eq!(t.contents(), None);
    assert_eq!(t.fill(8, 10), Ok(10));
}
