//! 真实操作、结算边界与跨线程存档继续运行。
use mw_mod_endgame::{EndgameModule, EndgameSnapshot, ENDGAME_ID};
use mw_runtime::coord;
use mw_runtime::{BlockPos, MemoryStore, ModuleSet, RawCmd, World, WorldConfig};
fn world(threads: usize) -> World {
    ModuleSet::new()
        .add(EndgameModule)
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
        target: ENDGAME_ID.into(),
        payload: payload.as_bytes().to_vec(),
        expected_revision: w.revision(ENDGAME_ID).unwrap(),
    }
}
fn view(w: &World) -> &EndgameSnapshot {
    w.snapshot::<EndgameSnapshot>().unwrap().1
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
use mw_mod_endgame::Status;
fn status(w: &World, x: i32) -> Status {
    view(w)[&BlockPos::new(coord(x), 0, 0)].status.clone()
}
#[test]
fn full_power_only_and_once_per_pickup() {
    let mut w = setup(&["place 0 0 0 collector 3", "power 0 0 0 59"]);
    w.advance(10_000).unwrap();
    assert_eq!(status(&w, 0), Status::Collector(0, 0));
    w.submit(cmd(&w, 2, "power 0 0 0 60")).unwrap();
    w.advance(99_000).unwrap();
    assert_eq!(status(&w, 0), Status::Collector(0, 297_000));
    round_trip(&mut w);
    w.advance(1_000).unwrap();
    assert_eq!(status(&w, 0), Status::Collector(1, 0));
    let c = cmd(&w, 3, "take 0 0 0");
    assert_eq!(w.submit(c.clone()).unwrap(), w.submit(c).unwrap());
    assert_eq!(status(&w, 0), Status::Collector(0, 0));
}
#[test]
fn samples_yield_remainders_and_forge_orders() {
    let mut w = setup(&[
        "place 0 0 0 resolver",
        "feed 0 0 0 2 200000",
        "power 0 0 0 2000",
        "place 1 0 0 catalyst",
        "order 1 0 0 2",
        "power 1 0 0 50",
    ]);
    w.advance(19_000).unwrap();
    round_trip(&mut w);
    w.advance(21_000).unwrap();
    assert!(matches!(status(&w, 1), Status::Catalyst(2, 0, 0, ..)));
    w.advance(560_000).unwrap();
    assert_eq!(
        status(&w, 0),
        Status::Resolver(1, 10, 80_000, 1_200_000_000)
    );
    round_trip(&mut w);
    w.advance(600_000).unwrap();
    assert_eq!(
        status(&w, 0),
        Status::Resolver(2, 21, 160_000, 2_400_000_000)
    );
}
#[test]
fn layers_reject_energy_loss_and_keep_sub_units() {
    let mut w = setup(&["place 0 0 0 tower 2", "power 0 0 0 1000000001"]);
    w.advance(1001).unwrap();
    w.submit(cmd(&w, 2, "power 0 0 0 0")).unwrap();
    let before = status(&w, 0);
    assert_eq!(before, Status::Tower(2, 1_001_000_001_001, 0));
    assert!(w.submit(cmd(&w, 3, "layer 0 0 0 remove")).is_err());
    assert_eq!(status(&w, 0), before);
    w.submit(cmd(&w, 4, "demand 0 0 0 4000000000")).unwrap();
    round_trip(&mut w);
    w.advance(1000).unwrap();
    assert_eq!(status(&w, 0), Status::Tower(2, 0, 1_001_000_001_001));
}

#[test]
fn disabled_endgame_keeps_inflight_forge_and_cannot_accept_orders() {
    use mw_runtime::StateStore;

    let mut w = setup(&["place 0 0 0 catalyst", "order 0 0 0 2", "power 0 0 0 50"]);
    w.advance(19_000).unwrap();
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let bytes = store.read_state("base-endgame").unwrap().unwrap();
    let mut off = ModuleSet::new()
        .add(EndgameModule)
        .disable(ENDGAME_ID)
        .build(WorldConfig::default())
        .unwrap();
    off.load(&mut store).unwrap();
    assert!(off.snapshot::<EndgameSnapshot>().is_none());
    assert!(off.submit(cmd(&w, 4, "order 0 0 0 2")).is_err());
    off.advance(1000).unwrap();
    off.save(&mut store).unwrap();
    assert_eq!(store.read_state("base-endgame").unwrap().unwrap(), bytes);
    let mut resumed = world(4);
    resumed.load(&mut store).unwrap();
    assert_eq!(view(&w), view(&resumed));
    resumed.advance(20_000).unwrap();
    assert!(matches!(status(&resumed, 0), Status::Catalyst(2, 0, 0, ..)));
}
