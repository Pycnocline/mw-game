//! 重启保留设备的接入优先级，大容量机器的总数与拆机回执不回绕。
use mw_mod_machine::{AllocStrategy, MachineModule, MachineSnapshot, RecipeSpec, MACHINE_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};
fn world() -> World {
    let recipe = RecipeSpec {
        id: 1,
        name: "base:part".into(),
        min_tier: 1,
        inputs: vec![(1, 2)],
        outputs: vec![(2, 1)],
        duration_ms: 1000,
        power: 20,
    };
    ModuleSet::new()
        .add(MachineModule::new(AllocStrategy::Flow, vec![recipe]))
        .build(WorldConfig::default())
        .unwrap()
}
fn submit(w: &mut World, id: u64, s: &str) -> Vec<u8> {
    let c = RawCmd {
        target: MACHINE_ID.into(),
        op: id,
        player: 1,
        expected_revision: w.revision(MACHINE_ID).unwrap(),
        payload: s.as_bytes().to_vec(),
    };
    let answer = w.submit(c.clone()).unwrap();
    assert_eq!(w.submit(c).unwrap(), answer);
    answer.output
}
fn view(w: &World) -> &MachineSnapshot {
    w.snapshot::<MachineSnapshot>().unwrap().1
}

#[test]
fn first_installed_keeps_power_after_save() {
    let mut w = world();
    for (i, s) in [
        "power 20",
        "place_machine 5 0 0 1 1 64",
        "place_machine 1 0 0 1 1 64",
        "insert 5 0 0 1 2",
        "insert 1 0 0 1 2",
        "order 5 0 0 1 1",
        "order 1 0 0 1 1",
    ]
    .iter()
    .enumerate()
    {
        submit(&mut w, i as u64, s);
    }
    let mut save = MemoryStore::default();
    w.save(&mut save).unwrap();
    let mut resumed = world();
    resumed.load(&mut save).unwrap();
    w.advance(1000).unwrap();
    resumed.advance(1000).unwrap();
    assert_eq!(view(&w), view(&resumed));
    assert_eq!(view(&w).machines[1].output_total, 1);
    assert_eq!(view(&w).machines[0].output_total, 0);
}
#[test]
fn wide_refund_counts_running_batches_without_reservations() {
    let mut w = world();
    for (i, s) in [
        "power 20",
        "place_machine 0 0 0 1 1 4294967295",
        "insert 0 0 0 1 4294967295",
        "insert 0 0 0 2 1",
        "order 0 0 0 1 1",
    ]
    .iter()
    .enumerate()
    {
        submit(&mut w, i as u64, s);
    }
    assert_eq!(view(&w).machines[0].input_total, 1u64 << 32);
    w.advance(500).unwrap();
    submit(&mut w, 5, "insert 0 0 0 1 2");
    assert_eq!(
        submit(&mut w, 6, "remove_machine 0 0 0"),
        ((1u64 << 32) + 2).to_le_bytes()
    );
    submit(&mut w, 7, "place_machine 0 0 0 1 1 10");
    submit(&mut w, 8, "insert 0 0 0 2 8");
    assert_eq!(
        submit(&mut w, 9, "remove_machine 0 0 0"),
        8u32.to_le_bytes()
    );
}

#[test]
fn earliest_furnace_keeps_heating_and_brick_overflow_is_rejected() {
    let mut w = world();
    for (i, s) in [
        "power 40",
        "place_furnace 5 0 0 40 1 1500 1000 20",
        "place_furnace 1 0 0 40 1 1500 1000 20",
        "furnace_bricks 5 0 0 4294967295",
        "furnace_bricks 1 0 0 1",
        "furnace_order 5 0 0 1 1500",
        "furnace_order 1 0 0 1 1500",
    ]
    .iter()
    .enumerate()
    {
        submit(&mut w, i as u64, s);
    }
    let before = w.digest();
    assert!(w
        .submit(RawCmd {
            target: MACHINE_ID.into(),
            op: 7,
            player: 1,
            expected_revision: w.revision(MACHINE_ID).unwrap(),
            payload: b"furnace_bricks 5 0 0 1".to_vec()
        })
        .is_err());
    assert_eq!(w.digest(), before);
    let mut save = MemoryStore::default();
    w.save(&mut save).unwrap();
    let mut resumed = world();
    resumed.load(&mut save).unwrap();
    w.advance(1000).unwrap();
    resumed.advance(1000).unwrap();
    assert_eq!(view(&w), view(&resumed));
    assert_eq!(view(&w).furnaces[1].temp_deg, 100);
    assert_eq!(view(&w).furnaces[0].temp_deg, 0);
}
