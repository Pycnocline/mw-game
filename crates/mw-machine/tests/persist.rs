mod persist_rig;
use mw_machine::*;
use mw_save::Persist;
use persist_rig::*;

#[test]
fn machine_with_a_running_batch_comes_back_exactly() {
    let mut a = rig();
    a.place(p(1), a.press);
    a.place(p(2), a.wire);
    a.place(p(3), a.burner);
    let id = a.factory.machines.machine_at(p(1)).unwrap();
    {
        let mut m = a.factory.plant.machine_mut(id);
        m.input.insert(ORE, 30);
        m.set_order(recipe(), 5, 0).unwrap();
    }
    a.factory.plant.grid_mut().add_fuel(0, 40_000);
    a.factory.tick_to(400).unwrap();
    let before = a.factory.plant.machine(id).capture();
    assert!(!before.batches.is_empty(), "batch should be mid-run");
    let (m, e) = save(&mut a);

    let mut b = rig();
    load(&mut b, &m, &e);
    b.place(p(1), b.press);
    b.place(p(2), b.wire);
    b.place(p(3), b.burner);
    let id2 = b.factory.machines.machine_at(p(1)).unwrap();
    assert_eq!(b.factory.plant.machine(id2).capture(), before);
}

#[test]
fn fuel_and_charge_survive() {
    let mut a = rig();
    a.place(p(3), a.burner);
    a.place(p(5), a.bank);
    a.factory.plant.grid_mut().add_fuel(0, 24_000);
    a.factory.plant.grid_mut().set_stored(0, 12_345);
    let (m, e) = save(&mut a);

    let mut b = rig();
    load(&mut b, &m, &e);
    b.place(p(3), b.burner);
    b.place(p(5), b.bank);
    assert_eq!(b.factory.plant.grid().fuel(0), 24_000);
    assert_eq!(b.factory.plant.grid().stored(0), 12_345);
}

#[test]
fn state_for_unloaded_blocks_is_kept_and_written_again() {
    let mut a = rig();
    a.place(p(1), a.press);
    let id = a.factory.machines.machine_at(p(1)).unwrap();
    a.factory.plant.machine_mut(id).input.insert(ORE, 11);
    let (m, e) = save(&mut a);

    let mut b = rig();
    load(&mut b, &m, &e);
    // The chunk never loads this session; saving again keeps the machine's stock.
    let (m2, e2) = save(&mut b);
    let mut c = rig();
    load(&mut c, &m2, &e2);
    c.place(p(1), c.press);
    let id = c.factory.machines.machine_at(p(1)).unwrap();
    assert_eq!(c.factory.plant.machine(id).input.count(ORE), 11);
}

#[test]
fn placing_a_different_block_discards_parked_state() {
    let mut a = rig();
    a.place(p(1), a.press);
    let id = a.factory.machines.machine_at(p(1)).unwrap();
    a.factory.plant.machine_mut(id).input.insert(ORE, 11);
    let (m, e) = save(&mut a);

    let mut b = rig();
    load(&mut b, &m, &e);
    b.place(p(1), b.burner);
    b.place(p(1), b.press);
    let id = b.factory.machines.machine_at(p(1)).unwrap();
    assert_eq!(b.factory.plant.machine(id).input.count(ORE), 0);
}

#[test]
fn unknown_items_are_dropped_and_bad_data_is_an_error() {
    let mut a = rig();
    a.place(p(1), a.press);
    let id = a.factory.machines.machine_at(p(1)).unwrap();
    {
        let mut m = a.factory.plant.machine_mut(id);
        m.input.insert(ORE, 4);
        m.input.insert(99, 5);
    }
    let (m, e) = save(&mut a);
    let mut b = rig();
    load(&mut b, &m, &e);
    b.place(p(1), b.press);
    let id = b.factory.machines.machine_at(p(1)).unwrap();
    assert_eq!(b.factory.plant.machine(id).input.count(ORE), 4);
    assert_eq!(b.factory.plant.machine(id).input.count(99), 0);

    let mut c = rig();
    let mut s = MachinesSave {
        factory: &mut c.factory,
        names: &Names,
    };
    assert!(s.load_state(&[1, 2, 3]).is_err());
    assert!(s.load_state(&m[..m.len() - 3]).is_err());
}
