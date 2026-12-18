//! 真实操作、结算边界与跨线程存档继续运行。
use mw_mod_gridstore::{GridStoreModule, GridStoreSnapshot, GRIDSTORE_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};
fn world(threads: usize) -> World {
    ModuleSet::new()
        .add(GridStoreModule)
        .build(WorldConfig {
            threads,
            ..WorldConfig::default()
        })
        .unwrap()
}
fn cmd(w: &World, op: u64, payload: &str) -> RawCmd {
    RawCmd {
        player: 1,
        op,
        target: GRIDSTORE_ID.into(),
        payload: payload.as_bytes().to_vec(),
        expected_revision: w.revision(GRIDSTORE_ID).unwrap(),
    }
}
fn view(w: &World) -> &GridStoreSnapshot {
    w.snapshot::<GridStoreSnapshot>().unwrap().1
}
fn setup(ops: &[&str]) -> World {
    let mut w = world(1);
    for (id, op) in ops.iter().enumerate() {
        let c = cmd(&w, id as u64, op);
        let r = w.submit(c.clone()).unwrap();
        assert_eq!(w.submit(c).unwrap(), r);
    }
    w
}
fn round_trip(w: &mut World) {
    let mut save = MemoryStore::default();
    w.save(&mut save).unwrap();
    for n in [1, 2, 4, 8] {
        let mut resumed = world(n);
        resumed.load(&mut save).unwrap();
        assert_eq!(view(w), view(&resumed));
        let mut full = world(1);
        full.load(&mut save).unwrap();
        full.advance(2471).unwrap();
        for dt in [3, 561, 1000, 907] {
            resumed.advance(dt).unwrap();
        }
        assert_eq!(view(&full), view(&resumed));
        assert_eq!(full.digest(), resumed.digest());
    }
}
#[test]
fn cable_budget_shared_and_resume() {
    let mut w = setup(&[
        "cabinet_add 1 2",
        "cabinet_mode 1 90 0",
        "pumped_add 2 1000 5 recompute",
        "pumped_mode 2 90 0",
        "line_add 1 1 1 1",
    ]);
    w.advance(1000).unwrap();
    assert_eq!(view(&w).total_charged_mu, 60_000);
    assert_eq!(view(&w).cabinets[0].stored_mu, 60_000);
    assert_eq!(view(&w).stations[0].stored_mu, 0);
    assert_eq!(view(&w).meter_last_power, 60);
    w.submit(cmd(&w, 6, "cabinet_mode 1 0 0")).unwrap();
    w.advance(1000).unwrap();
    assert_eq!(view(&w).stations[0].stored_mu, 48_000);
    round_trip(&mut w);
    w.submit(cmd(&w, 7, "pumped_mode 2 0 90")).unwrap();
    w.advance(1000).unwrap();
    assert_eq!(view(&w).total_discharged_mu, 43_200);
}
