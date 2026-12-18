//! 真实操作、结算边界与跨线程存档继续运行。
use mw_mod_reactor::{ReactorModule, ReactorSnapshot, REACTOR_ID};
use mw_runtime::{BlockPos, MemoryStore, ModuleSet, RawCmd, World, WorldConfig};
fn world(threads: usize) -> World {
    ModuleSet::new()
        .add(ReactorModule)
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
        target: REACTOR_ID.into(),
        payload: payload.as_bytes().to_vec(),
        expected_revision: w.revision(REACTOR_ID).unwrap(),
    }
}
fn view(w: &World) -> &ReactorSnapshot {
    w.snapshot::<ReactorSnapshot>().unwrap().1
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
fn board_depletion_heat_and_ring_feed() {
    use mw_mod_reactor::Status;
    let mut w = setup(&[
        "place 0 0 0 fission",
        "rod 0 0 0 2 2",
        "place 1 0 0 enriched 1 off",
        "supply 1 0 0 10000 10000 0 10000",
        "load 1 0 0 100 1000",
        "place 2 0 0 fusion 5",
        "feed 2 0 0 20 20",
        "power 2 0 0 4860",
    ]);
    assert!(w.submit(cmd(&w, 60, "rod 0 0 0 2 2")).is_err());
    w.advance(1000).unwrap();
    let a = BlockPos::new(0, 0, 0);
    assert_eq!(view(&w)[&a].energy_mu, 20000);
    assert_eq!(view(&w)[&BlockPos::new(1, 0, 0)].energy_mu, 100000);
    w.submit(cmd(&w, 65, "stop 0 0 0 on")).unwrap();
    w.advance(413000).unwrap();
    assert_eq!(view(&w)[&a].energy_mu, 20000);
    let ring = &view(&w)[&BlockPos::new(2, 0, 0)];
    assert!(matches!(ring.status, Status::Ring(_, _, [0, 0], 10)));
    round_trip(&mut w);
}

#[test]
fn coolant_limit_recovery_standby_and_disabled_domain() {
    use mw_mod_reactor::Status;
    use mw_reactor::enriched::Limit;
    use mw_runtime::StateStore;

    let mut w = setup(&[
        "place 0 0 0 enriched 1 off",
        "supply 0 0 0 10000 0 0 10000",
        "load 0 0 0 100 1000",
    ]);
    let pos = BlockPos::new(0, 0, 0);
    w.advance(1000).unwrap();
    let Status::Enriched(tanks, Limit::Coolant) = &view(&w)[&pos].status else {
        panic!("缺冷却介质时应停止")
    };
    assert_eq!(
        (tanks.fuel_ul, tanks.waste_room_ul, view(&w)[&pos].energy_mu),
        (10000, 10000, 0)
    );
    let c = cmd(&w, 4, "supply 0 0 0 0 1000 0 0");
    assert_eq!(w.submit(c.clone()).unwrap(), w.submit(c).unwrap());
    w.advance(1000).unwrap();
    let Status::Enriched(tanks, Limit::None) = &view(&w)[&pos].status else {
        panic!("恢复后应重新供电")
    };
    assert_eq!(view(&w)[&pos].energy_mu, 100_000);
    assert_eq!(tanks.coolant_ul, 0);
    assert!(tanks.fuel_ul < 10000);
    assert_eq!(tanks.fuel_ul, tanks.waste_room_ul);
    w.submit(cmd(&w, 5, "load 0 0 0 0 1000")).unwrap();
    assert!(matches!(
        view(&w)[&pos].status,
        Status::Enriched(_, Limit::Demand)
    ));
    assert_eq!(w.next_wake_ms(), None);

    let mut save = MemoryStore::default();
    w.save(&mut save).unwrap();
    let bytes = save.read_state("base-reactor").unwrap().unwrap();
    let mut off = ModuleSet::new()
        .add(ReactorModule)
        .disable(REACTOR_ID)
        .build(WorldConfig::default())
        .unwrap();
    off.load(&mut save).unwrap();
    off.advance(10_000).unwrap();
    assert!(off.snapshot::<ReactorSnapshot>().is_none());
    off.save(&mut save).unwrap();
    assert_eq!(save.read_state("base-reactor").unwrap().unwrap(), bytes);
    let mut resumed = world(4);
    resumed.load(&mut save).unwrap();
    assert_eq!(view(&w), view(&resumed));
    assert_eq!(resumed.now_ms(), 12_000);
}
