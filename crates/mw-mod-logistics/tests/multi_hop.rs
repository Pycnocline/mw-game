//! 连续箱间运输必须逐段计时。同刻的腾位和装箱应传播到所有受影响的线路。
use mw_mod_logistics::{LogisticsModule, LogisticsSnapshot, LOGISTICS_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};

fn world(threads: usize) -> World {
    ModuleSet::new()
        .add(LogisticsModule)
        .build(WorldConfig {
            threads,
            tick_ms: if threads == 1 { 50 } else { 1000 },
            ..Default::default()
        })
        .unwrap()
}

fn run(w: &mut World, op: u64, body: &str) {
    let cmd = RawCmd {
        target: LOGISTICS_ID.into(),
        player: 1,
        op,
        expected_revision: w.revision(LOGISTICS_ID).unwrap(),
        payload: body.as_bytes().to_vec(),
    };
    let out = w.submit(cmd.clone()).unwrap();
    assert_eq!(w.submit(cmd).unwrap(), out);
}

fn chain(reverse: bool, capacity: u32) -> World {
    let mut w = world(1);
    for i in 0..4 {
        run(&mut w, i + 1, &format!("chest_add {i} 0 0 1 {capacity}"));
    }
    let mut links = [
        "link_item 0 0 0 1 0 0 1 1",
        "link_item 1 0 0 2 0 0 1 1",
        "link_item 2 0 0 3 0 0 1 1",
    ];
    if reverse {
        links.reverse();
    }
    for (i, link) in links.into_iter().enumerate() {
        run(&mut w, i as u64 + 5, link);
    }
    w
}

fn snapshot(w: &World) -> &LogisticsSnapshot {
    w.snapshot::<LogisticsSnapshot>().unwrap().1
}

fn check(w: &World, stock: [u32; 4], packets: u64) {
    let s = snapshot(w);
    assert_eq!(s.chests.iter().map(|c| c.total).collect::<Vec<_>>(), stock);
    assert_eq!(s.items_in_transit, packets);
    assert_eq!(
        s.items_stored,
        stock.into_iter().map(u64::from).sum::<u64>()
    );
}

fn reload(w: &World) -> World {
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut resumed = world(8);
    resumed.load(&mut store).unwrap();
    assert_eq!(w.digest(), resumed.digest());
    resumed
}

#[test]
fn each_hop_waits_for_its_own_service_time_in_both_registration_orders() {
    for reverse in [false, true] {
        let mut w = chain(reverse, 64);
        run(&mut w, 8, "chest_put 0 0 0 3 4");
        for i in 0..3 {
            check(&w, [0; 4], 4);
            let busy = snapshot(&w)
                .lines
                .iter()
                .filter(|line| line.room == 0)
                .map(|line| line.from.x)
                .collect::<Vec<_>>();
            assert_eq!(busy, [i]);
            w.advance(499).unwrap();
            check(&w, [0; 4], 4);
            w = reload(&w);
            w.advance(1).unwrap();
        }
        assert_eq!(w.now_ms(), 1_500);
        check(&w, [0, 0, 0, 4], 0);
        assert_eq!(w.next_wake_ms(), None);
    }
}

#[test]
fn freeing_the_last_chest_propagates_backpressure_through_the_whole_chain() {
    for reverse in [false, true] {
        let mut w = chain(reverse, 4);
        // 三包在途，两个中继箱均满。末段交货后立即从 C 补包，继而释放 B。
        for (i, x) in [0, 1, 2, 1, 2].into_iter().enumerate() {
            run(&mut w, i as u64 + 8, &format!("chest_put {x} 0 0 3 4"));
        }
        check(&w, [0, 4, 4, 0], 12);
        w.advance(500).unwrap();
        check(&w, [0, 4, 4, 4], 8);
        let mut resumed = reload(&w);
        w.advance(500).unwrap();
        resumed.advance(123).unwrap();
        resumed.advance(377).unwrap();
        check(&resumed, [0, 4, 4, 4], 8);
        assert_eq!(w.digest(), resumed.digest());
        assert_eq!(resumed.next_wake_ms(), None);
    }
}

#[test]
fn cycle_cannot_route_a_new_packet_twice_at_the_same_instant() {
    let mut w = chain(false, 64);
    run(&mut w, 8, "link_item 3 0 0 0 0 0 1 1");
    run(&mut w, 9, "chest_put 0 0 0 3 4");
    for i in 1..=8 {
        w.advance(500).unwrap();
        check(&w, [0; 4], 4);
        let busy = snapshot(&w)
            .lines
            .iter()
            .find(|line| line.room == 0)
            .unwrap();
        assert_eq!(busy.from.x, i % 4);
        assert_eq!(w.next_wake_ms(), Some(w.now_ms() + 500));
    }
}

#[test]
fn returning_after_a_long_disable_keeps_in_flight_goods_and_charges_the_next_hop() {
    let mut w = chain(false, 64);
    run(&mut w, 8, "chest_put 0 0 0 3 4");
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut off = ModuleSet::new()
        .add(LogisticsModule)
        .disable(LOGISTICS_ID)
        .build(WorldConfig::default())
        .unwrap();
    off.load(&mut store).unwrap();
    off.advance(5_000_000_000).unwrap();
    off.save(&mut store).unwrap();

    let mut resumed = world(8);
    resumed.load(&mut store).unwrap();
    resumed.advance(1).unwrap();
    check(&resumed, [0; 4], 4);
    resumed.advance(999).unwrap();
    check(&resumed, [0; 4], 4);
    resumed.advance(1).unwrap();
    check(&resumed, [0, 0, 0, 4], 0);
}
