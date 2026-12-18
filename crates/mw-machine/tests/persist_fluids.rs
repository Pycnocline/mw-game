mod persist_rig;
use mw_machine::*;
use persist_rig::*;

#[test]
fn fluid_tanks_and_running_fluid_batches_survive() {
    let mut a = rig();
    a.place(p(1), a.press);
    a.place(p(2), a.wire);
    a.place(p(3), a.burner);
    let id = a.factory.machines.machine_at(p(1)).unwrap();
    let fluid = Recipe {
        id: 11,
        min_tier: 0,
        inputs: vec![],
        outputs: vec![],
        fluids: FluidIo {
            inputs: vec![(1, 1_000)],
            outputs: vec![(2, 800)],
            ..Default::default()
        },
        modes: vec![Mode {
            duration_ms: 1000,
            power: 10,
        }],
    };
    {
        let mut m = a.factory.plant.machine_mut(id);
        m.tanks_in[0].write().unwrap().fill(1, 2_500).unwrap();
        m.set_order(fluid, 3, 0).unwrap();
    }
    a.factory.plant.grid_mut().add_fuel(0, 40_000);
    a.factory.tick_to(400).unwrap();
    let before = a.factory.plant.machine(id).capture();
    assert!(!before.batches.is_empty(), "batch should be mid-run");
    assert_eq!(before.reserved_out, vec![1_600]);
    let (m, e) = save(&mut a);

    let mut b = rig();
    load(&mut b, &m, &e);
    b.place(p(1), b.press);
    b.place(p(2), b.wire);
    b.place(p(3), b.burner);
    let id2 = b.factory.machines.machine_at(p(1)).unwrap();
    assert_eq!(b.factory.plant.machine(id2).capture(), before);
}
