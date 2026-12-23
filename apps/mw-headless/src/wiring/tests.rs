//! 用一套真实操作对每个模块核对跨线程、切段、存档、幂等和停用。
use super::*;
use mw_runtime::MemoryStore;

fn complete_world(n: usize) -> World {
    let mut set = ModuleSet::new();
    set.add(mw_mod_power::PowerModule::new(mw_mod_power::Strategy::Flow));
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/mw-content/data/catalog");
    extend(&mut set, Some(&dir), None).unwrap();
    let world = set
        .build(WorldConfig {
            threads: n,
            seed: 42,
            ..Default::default()
        })
        .unwrap();
    for shard in mw_content::load_dir(&dir).unwrap() {
        for e in &shard.entries {
            assert!(world.handle(&e.kind, &e.id).is_some(), "未登记 {}", e.id);
        }
    }
    world
}

#[test]
fn all_catalog_entries_survive_full_game_replay() {
    let mut w = complete_world(1);
    let mut first = 0;
    for scenario in catalog::catalog() {
        scenario.apply_from(&mut w, true, first, true).unwrap();
        first += scenario.commands.len() as u64;
    }
    w.advance(1337).unwrap();
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let at_save = w.digest();
    w.advance(8663).unwrap();
    let machines = w.snapshot::<mw_mod_machine::MachineSnapshot>().unwrap().1;
    assert_eq!(machines.machines[0].output_total, 3, "有电时三批工件应完工");
    for n in [2, 4, 8] {
        let mut copy = complete_world(n);
        copy.load(&mut store).unwrap();
        assert_eq!(at_save, copy.digest());
        for t in [1, 99, 53, 8510] {
            copy.advance(t).unwrap();
        }
        assert_eq!(w.digest(), copy.digest(), "{n} 线程全模块回放");
    }
}

fn command(w: &mut World, op: u64, target: &str, payload: &str) {
    let c = RawCmd {
        target: target.into(),
        player: 1,
        op,
        expected_revision: w.revision(target).unwrap(),
        payload: payload.as_bytes().to_vec(),
    };
    let receipt = w
        .submit(c.clone())
        .unwrap_or_else(|e| panic!("{payload} {e:?}"));
    assert_eq!(w.submit(c), Ok(receipt));
}

#[test]
fn only_connected_fuel_can_complete_a_batch() {
    use mw_mod_machine::{MachineSnapshot, MACHINE_ID as M};
    use mw_mod_power::{PowerReading, BLOCK_POWER_ID as P};
    let mut w = complete_world(1);
    for (i, (id, op)) in [
        ("base:power", "supply 0 20"),
        ("base:power", "demand 0 20"),
        (P, "place 3 0 0 base:generator"),
        (P, "fuel 3 0 0 base:coal 1"),
        (M, "place_machine 3 0 2 1 1 64"),
        (M, "insert 3 0 2 1 2"),
        (M, "order 3 0 2 1 1"),
    ]
    .iter()
    .enumerate()
    {
        command(&mut w, i as u64 + 1, id, op);
    }
    let fuel = |w: &World| {
        w.snapshot::<PowerReading>().unwrap().1.energy[&mw_world::BlockPos::new(3, 0, 0)]
    };
    let diag = |w: &World| w.snapshot::<MachineSnapshot>().unwrap().1.machines[0].clone();
    let start = fuel(&w);
    w.advance(1000).unwrap();
    assert_eq!(
        (diag(&w).input_total, diag(&w).energy_used, fuel(&w)),
        (2, 0, start)
    );
    command(&mut w, 8, P, "place 3 0 1 base:cable");
    w.advance(400).unwrap();
    assert_eq!(diag(&w).progress_ms, Some(400));
    assert_eq!(start - fuel(&w), 8000);
    command(&mut w, 9, P, "remove 3 0 1");
    w.advance(600).unwrap();
    assert_eq!(diag(&w).progress_ms, Some(400));
    assert_eq!(start - fuel(&w), 8000);
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    for n in [1, 2, 4, 8] {
        let mut resumed = complete_world(n);
        resumed.load(&mut store).unwrap();
        command(&mut resumed, 10, P, "place 3 0 1 base:cable");
        resumed.advance(600).unwrap();
        let m = diag(&resumed);
        assert_eq!(
            (m.output_total, m.energy_used, start - fuel(&resumed)),
            (1, 20000, 20000)
        );
    }
}

#[test]
fn desk_follows_real_stock_directed_lines_and_backpressure() {
    use mw_mod_automation::{AutomationSnapshot, Route, AUTOMATION_ID as A};
    use mw_mod_logistics::LOGISTICS_ID as L;
    let mut w = complete_world(1);
    for (i, (id, op)) in [
        (A, "place 0 0 0 1 1"),
        (A, "watch 0 0 0 base:coal 5"),
        (A, "bind 0 0 0 base:coal 3 0 0 0 2 0 0 4"),
        (L, "chest_add 0 0 0 1 64"),
        (L, "chest_add 1 0 0 1 64"),
        (L, "chest_add 2 0 0 1 8"),
        (L, "link_item 0 0 0 1 0 0 1 1"),
        (L, "link_item 2 0 0 1 0 0 1 1"),
    ]
    .iter()
    .enumerate()
    {
        command(&mut w, i as u64 + 1, id, op);
    }
    let desk = |w: &World| {
        w.snapshot::<AutomationSnapshot>().unwrap().1[&mw_runtime::BlockPos::new(0, 0, 0)].clone()
    };
    w.advance(1000).unwrap();
    assert_eq!(desk(&w).route, Route::Unreachable);
    command(&mut w, 9, L, "unlink_item 2 0 0 1 0 0");
    command(&mut w, 10, L, "link_item 1 0 0 2 0 0 1 1");
    command(&mut w, 11, L, "chest_put 0 0 0 3 4");
    w.advance(1000).unwrap();
    let expected = Route::Ready {
        path: vec![[0, 0, 0], [1, 0, 0], [2, 0, 0]],
        travel_ms: 1000,
    };
    assert_eq!(desk(&w).route, expected);
    assert_eq!(desk(&w).alerts["base:coal"].stock, Some(4));
    assert_eq!(desk(&w).alerts["base:coal"].delivered, 1);
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut loaded = complete_world(8);
    loaded.load(&mut store).unwrap();
    assert_eq!(desk(&w), desk(&loaded));
    command(&mut loaded, 12, L, "chest_put 2 0 0 3 1");
    loaded.advance(1000).unwrap();
    assert_eq!(desk(&loaded).alerts["base:coal"].stock, Some(5));
    assert_eq!(desk(&loaded).route, Route::Blocked);
    command(&mut loaded, 13, L, "unlink_item 1 0 0 2 0 0");
    loaded.advance(1000).unwrap();
    assert_eq!(desk(&loaded).route, Route::Unreachable);
    assert_eq!(desk(&loaded).alerts["base:coal"].delivered, 1);
}

#[test]
fn invalid_or_occupied_terminal_does_not_modify_the_world() {
    use mw_mod_machine::MACHINE_ID as M;
    use mw_mod_power::BLOCK_POWER_ID as P;
    let mut w = complete_world(1);
    command(&mut w, 1, P, "place 0 0 0 base:generator");
    command(&mut w, 2, M, "place_machine 1 0 0 1 1 64");
    for (target, op) in [
        (M, "place_machine -2147483648 0 0 1 1 64"),
        (M, "place_machine 0 0 0 1 1 64"),
        (M, "place_rack 1 0 0 4 500"),
        (P, "place 1 0 0 base:cable"),
        (M, "power 200"),
    ] {
        let before = w.digest();
        let c = RawCmd {
            target: target.into(),
            player: 2,
            op: 1,
            expected_revision: w.revision(target).unwrap(),
            payload: op.as_bytes().to_vec(),
        };
        assert!(
            matches!(w.submit(c), Err(mw_runtime::CommandError::Rejected(_))),
            "{op}"
        );
        assert_eq!(before, w.digest());
    }
}

#[test]
fn changing_a_circuit_just_before_a_tick_cannot_retroactively_power_work() {
    use mw_mod_machine::{MachineSnapshot, MACHINE_ID as M};
    use mw_mod_power::{PowerReading, BLOCK_POWER_ID as P};
    let mut w = complete_world(1);
    for (i, (id, op)) in [
        (P, "place 0 0 0 base:generator"),
        (P, "fuel 0 0 0 base:coal 1"),
        (M, "place_machine 2 0 0 1 1 64"),
        (M, "insert 2 0 0 1 2"),
        (M, "order 2 0 0 1 1"),
    ]
    .iter()
    .enumerate()
    {
        command(&mut w, i as u64 + 1, id, op);
    }
    w.advance(49).unwrap();
    command(&mut w, 6, P, "place 1 0 0 base:cable");
    w.advance(1).unwrap();
    let m = &w.snapshot::<MachineSnapshot>().unwrap().1.machines[0];
    assert_eq!((m.progress_ms, m.energy_used), (Some(1), 20));
    let fuel = w.snapshot::<PowerReading>().unwrap().1.energy[&mw_world::BlockPos::new(0, 0, 0)];
    assert_eq!(fuel, 599_980);
    w.advance(7).unwrap();
    let before = w.digest();
    let invalid = RawCmd {
        player: 1,
        op: 7,
        target: P.into(),
        expected_revision: w.revision(P).unwrap(),
        payload: b"fuel 0 0 0 base:missing 1".to_vec(),
    };
    assert!(w.submit(invalid).is_err());
    assert_eq!(before, w.digest());
}

#[test]
fn first_machine_does_not_skip_solar_time() {
    use mw_mod_power::{PowerReading, BLOCK_POWER_ID as P};
    let read = |add| {
        let mut set = ModuleSet::new();
        set.add(machine().wired())
            .add(mw_mod_power::BlockPowerModule);
        pair(&mut set);
        let mut w = set.build(WorldConfig::default()).unwrap();
        for (i, payload) in [
            "place 0 0 0 base:solar_panel_t1",
            "place 1 0 0 base:cable",
            "place 2 0 0 base:battery",
        ]
        .iter()
        .enumerate()
        {
            command(&mut w, i as u64 + 1, P, payload);
        }
        w.advance(120500).unwrap();
        if add {
            command(&mut w, 4, "base:machine", "place_machine 100 0 0 1 1 64");
        }
        w.advance(500).unwrap();
        w.snapshot::<PowerReading>().unwrap().1.energy[&mw_world::BlockPos::new(2, 0, 0)]
    };
    assert_eq!(read(false), 302000);
    assert_eq!(read(true), 302000);
}
