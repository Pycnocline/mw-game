//! 验证跨存档的断线退货与游戏时钟，覆盖整秒之外的命令时刻。
use mw_mod_logistics::{LogisticsModule, LogisticsSnapshot, LOGISTICS_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, Reader, World, WorldConfig};

fn world(threads: usize, tick_ms: u32) -> World {
    ModuleSet::new()
        .add(LogisticsModule)
        .build(WorldConfig {
            threads,
            tick_ms,
            ..WorldConfig::default()
        })
        .unwrap()
}
fn cmd(w: &World, id: u64, s: &str) -> RawCmd {
    RawCmd {
        target: LOGISTICS_ID.into(),
        player: 1,
        op: id,
        expected_revision: w.revision(LOGISTICS_ID).unwrap(),
        payload: s.as_bytes().to_vec(),
    }
}
fn send(w: &mut World, id: u64, s: &str) {
    w.submit(cmd(w, id, s)).unwrap();
}
fn view(w: &World) -> &LogisticsSnapshot {
    w.snapshot::<LogisticsSnapshot>().unwrap().1
}
fn setup(w: &mut World) {
    for (id, s) in [
        "chest_add 0 0 0 1 4",
        "chest_add 2 0 0 1 4",
        "link_belt 0 0 0 2 0 0 1 1",
        "tank_add -1 4 0 2000",
        "tank_add 1 4 0 2000",
        "link_fluid -1 4 0 1 4 0 1 0",
        "tank_fill -1 4 0 1 1500",
    ]
    .iter()
    .enumerate()
    {
        send(w, id as u64, s);
    }
    w.advance(123).unwrap();
    send(w, 10, "chest_put 0 0 0 4 4");
}

#[test]
fn at_exact_ms_even_with_slow_host_and_mid_flight_load() {
    for tick in [10, 50, 1000] {
        let mut w = world(1, tick);
        setup(&mut w);
        assert!(w.handle("block", "base:pipe_t1").is_some());
        let mut store = MemoryStore::default();
        w.advance(271).unwrap();
        w.save(&mut store).unwrap();
        let mut restored = world(4, tick);
        restored.load(&mut store).unwrap();
        for dt in [0, 228, 1, 930] {
            restored.advance(dt).unwrap();
            w.advance(dt).unwrap();
            assert_eq!(view(&w), view(&restored));
            assert_eq!(
                view(&w).fluid_in_transit_ml + view(&w).fluid_stored_ml,
                1500
            );
            assert_eq!(
                view(&w).chests[1].total,
                if w.now_ms() >= 623 { 4 } else { 0 }
            );
        }
        assert_eq!(w.advance(8000).unwrap().systems_run, 0);
    }
}

#[test]
fn remove_once_returns_overflow_and_releases_fluid() {
    let mut w = world(2, 50);
    setup(&mut w);
    send(&mut w, 11, "chest_put 0 0 0 7 4");
    let op = cmd(&w, 12, "unlink_item 0 0 0 2 0 0");
    let receipt = w.submit(op.clone()).unwrap();
    assert_eq!(w.submit(op).unwrap(), receipt);
    let mut r = Reader::new(&receipt.output);
    assert_eq!((r.u32().unwrap(), r.u32().unwrap()), (4, 4));
    assert!(r.is_empty());
    assert_eq!(view(&w).items_in_transit, 0);
    assert_eq!(view(&w).items_stored, 4);
    send(&mut w, 13, "unlink_fluid -1 4 0 1 4 0");
    assert_eq!(view(&w).fluid_in_transit_ml, 0);
    assert_eq!(view(&w).fluid_stored_ml, 1500);
    let digest = w.digest();
    for s in [
        "link_item 0 0 0 2 0 0 4294967295 1",
        "link_fluid -1 4 0 1 4 0 1 4294967295",
        "chest_add 1 1 1 1024 4294967295",
    ] {
        assert!(w.submit(cmd(&w, 14, s)).is_err());
        assert_eq!(w.digest(), digest);
    }
}

#[test]
fn blocked_belt_wakes_after_long_idle() {
    let mut w = world(1, 50);
    for (id, s) in [
        "chest_add 0 0 0 1 4",
        "chest_add 1 0 0 1 4",
        "chest_add 2 0 0 1 4",
        "chest_put 0 0 0 1 4",
        "chest_put 1 0 0 1 4",
        "link_belt 0 0 0 1 0 0 1 1",
    ]
    .iter()
    .enumerate()
    {
        send(&mut w, id as u64, s);
    }
    w.advance(1000).unwrap();
    assert_eq!(view(&w).items_in_transit, 4);
    assert_eq!(w.advance(u64::from(u32::MAX) + 1).unwrap().systems_run, 0);
    send(&mut w, 7, "link_belt 1 0 0 2 0 0 1 1");
    w.advance(500).unwrap();
    assert_eq!(view(&w).items_stored + view(&w).items_in_transit, 8);
    assert_eq!(view(&w).chests[2].total, 4);
}
