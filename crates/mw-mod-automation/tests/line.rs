//! 真实操作、结算边界与跨线程存档继续运行。
use mw_mod_automation::{AutomationModule, AutomationSnapshot, AUTOMATION_ID};
use mw_runtime::{BlockPos, MemoryStore, ModuleSet, RawCmd, World, WorldConfig};
fn world(threads: usize) -> World {
    ModuleSet::new()
        .add(AutomationModule)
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
        target: AUTOMATION_ID.into(),
        payload: payload.as_bytes().to_vec(),
        expected_revision: w.revision(AUTOMATION_ID).unwrap(),
    }
}
fn view(w: &World) -> &AutomationSnapshot {
    w.snapshot::<AutomationSnapshot>().unwrap().1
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
use mw_mod_automation::{Reading, Route};
fn desk(w: &World) -> &Reading {
    &view(w)[&BlockPos::new(0, 0, 0)]
}
fn low() -> World {
    setup(&[
        "place 0 0 0 1 7",
        "watch 0 0 0 base:coal 20",
        "stock 0 0 0 base:coal 5",
    ])
}
#[test]
fn cannot_fire_while_blocked_or_disconnected() {
    let mut w = low();
    for (id, s) in [
        "node 0 0 0 0 0 0 5 3",
        "node 0 0 0 1 0 0 12 0",
        "node 0 0 0 2 0 0 7 3",
        "route 0 0 0 0 0 0 2 0 0 3",
    ]
    .iter()
    .enumerate()
    {
        w.submit(cmd(&w, id as u64 + 10, s)).unwrap();
    }
    w.advance(1_000).unwrap();
    assert_eq!(desk(&w).route, Route::Blocked);
    w.submit(cmd(&w, 21, "cut 0 0 0 1 0 0")).unwrap();
    w.advance(2_000).unwrap();
    assert_eq!(desk(&w).route, Route::Unreachable);
    assert_eq!(desk(&w).alerts["base:coal"].delivered, 0);
    w.submit(cmd(&w, 22, "node 0 0 0 1 0 0 12 3")).unwrap();
    assert_eq!(
        desk(&w).route,
        Route::Ready {
            path: vec![[0, 0, 0], [1, 0, 0], [2, 0, 0]],
            travel_ms: 24
        }
    );
    round_trip(&mut w);
    w.advance(1_000).unwrap();
    assert_eq!(desk(&w).alerts["base:coal"].last_ms, Some(4000));
}
#[test]
fn pause_budget_and_new_watch_cannot_reset_cooldown() {
    let mut w = low();
    w.advance(1_000).unwrap();
    assert_eq!(desk(&w).alerts["base:coal"].delivered, 1);
    w.submit(cmd(&w, 4, "watch 0 0 0 base:stone 25")).unwrap();
    w.advance(59_500).unwrap();
    assert_eq!(desk(&w).alerts["base:coal"].delivered, 1);
    round_trip(&mut w);
    w.submit(cmd(&w, 5, "pause 0 0 0")).unwrap();
    w.advance(5_000).unwrap();
    assert_eq!(desk(&w).alerts["base:coal"].delivered, 1);
    w.submit(cmd(&w, 6, "resume 0 0 0")).unwrap();
    w.advance(60_000 * 25).unwrap();
    assert_eq!(desk(&w).alerts["base:coal"].delivered, 24);
    assert_eq!(desk(&w).alerts["base:stone"].delivered, 0);
    assert_eq!(desk(&w).alerts["base:coal"].exhausted_day, Some(0));
    round_trip(&mut w);
    w.advance(86_400_000 - 1_565_500).unwrap();
    assert_eq!(desk(&w).alerts["base:coal"].delivered, 25);
}
#[test]
fn fastest_legal_path_and_recovered_stock() {
    let mut w = low();
    for (id, s) in [
        "node 0 0 0 0 0 0 5 8",
        "node 0 0 0 1 0 0 8 8",
        "node 0 0 0 0 1 0 3 8",
        "node 0 0 0 1 1 0 7 8",
        "route 0 0 0 0 0 0 1 1 0 3",
        "stock 0 0 0 base:coal 20",
    ]
    .iter()
    .enumerate()
    {
        w.submit(cmd(&w, id as u64 + 11, s)).unwrap();
    }
    assert_eq!(
        desk(&w).route,
        Route::Ready {
            path: vec![[0, 0, 0], [0, 1, 0], [1, 1, 0]],
            travel_ms: 15
        }
    );
    w.advance(30_000).unwrap();
    assert_eq!(desk(&w).alerts["base:coal"].delivered, 0);
}
