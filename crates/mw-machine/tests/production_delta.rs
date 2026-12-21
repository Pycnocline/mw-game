//! 生产增量必须在独立副本中逐行还原，不能只比较摘要。
mod common;
use common::*;
use mw_machine::{
    Factory, Inventory, Machine, OrderSelector, Plant, ProductionCursor, ProductionDelta,
    ProductionMirror, RegionalFreight,
};
use mw_power::*;
use std::sync::Arc;

const N: usize = 2073;
const FULL: Power = N as u64 * 20;

struct Reverse;
impl PageExecutor for Reverse {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        rows: &mut [T],
        page_size: usize,
        f: F,
    ) {
        for (i, page) in rows.chunks_mut(page_size).enumerate().rev() {
            f(i * page_size, page);
        }
    }
}

fn line() -> Factory {
    line_producing(PLATE)
}

fn line_producing(product: u32) -> Factory {
    let terminal = |node, seq| Port {
        node,
        seq,
        tier: 7,
        width: 1,
    };
    let grid = Grid::new(GridSpec {
        nodes: 12,
        links: (1..12)
            .map(|b| Link {
                a: 0,
                b,
                kind: LinkKind::Cable { rated_tier: 7 },
                capacity: 4_000,
            })
            .collect(),
        sources: vec![Source {
            port: Port {
                width: 2,
                ..terminal(0, 0)
            },
            ..source(FULL)
        }],
        stores: vec![],
    });
    let mut plant = Plant::new(grid, Box::new(FlowAllocator));
    for id in 0..N {
        let mut m = Machine::new(
            7,
            1,
            terminal(1 + id % 11, id as u32 + 1),
            Inventory::new(100_000),
            Inventory::new(100_000),
        );
        m.input.insert(ORE, 100_000);
        let mut recipe = stamp();
        recipe.outputs[0].0 = product;
        recipe.modes[0].duration_ms = [11, 17, 23][id % 3];
        m.set_order(recipe, 1000, 0).unwrap();
        plant.add_machine(m);
    }
    Factory::new(plant)
}

fn advance(f: &mut Factory, t: u64, power: Power) {
    let policy: Arc<OrderSelector> = Arc::new(|_, _| None);
    f.plant.grid_mut().set_free_output(0, power);
    f.tick_indexed(t, &Reverse, &policy, |_| {}).unwrap();
}

fn verify(m: &mut ProductionMirror, p: &Plant, d: ProductionDelta, input: u32, output: u32) {
    assert_eq!(d.now_ms(), p.now_ms());
    assert!(m.apply(d));
    let mut rows = vec![];
    m.materialize(&Reverse, &mut rows);
    let expected = p.production_snapshot(input, output);
    assert_eq!(rows.len(), expected.len());
    for (actual, want) in rows.iter().zip(expected.iter()) {
        assert_eq!(actual, want, "at {}", p.now_ms());
        assert_eq!(m.row(want.id).as_ref(), Some(want));
    }
    assert!(m.row(usize::MAX).is_none());
}

#[test]
fn unchanged_grants_send_only_time_even_across_completions() {
    let mut f = line();
    let mut cursor = ProductionCursor::default();
    let mut mirror = ProductionMirror::default();
    for (t, power, pages, rows) in [
        (0, FULL, 9, N),
        (1, FULL, 0, 0),
        (11, FULL, 0, 0),
        (100, FULL, 0, 0),
        (100, FULL - 20, 1, 25),
        (101, FULL - 20, 0, 0),
        (101, FULL, 1, 25),
        (210, FULL, 0, 0),
        (210, 0, 9, N),
        (700, 0, 0, 0),
        (700, FULL, 9, N),
        (900, FULL, 0, 0),
    ] {
        advance(&mut f, t, power);
        let d = cursor.read(&f.plant, ORE, PLATE, &Reverse);
        assert_eq!(
            (d.changed_pages(), d.changed_rows()),
            (pages, rows),
            "at {t}"
        );
        verify(&mut mirror, &f.plant, d, ORE, PLATE);
    }

    // 即使读者错过整个停电周期，相同的最终授权也不能掩盖暂停时长。
    advance(&mut f, 901, 0);
    advance(&mut f, 937, FULL);
    let d = cursor.read(&f.plant, ORE, PLATE, &Reverse);
    assert_eq!(d.changed_rows(), N);
    verify(&mut mirror, &f.plant, d, ORE, PLATE);
}

#[test]
fn staggered_brownouts_match_all_counters_with_infrequent_reads() {
    let mut f = line();
    let mut cursor = ProductionCursor::default();
    let mut mirror = ProductionMirror::default();
    for i in 0..75 {
        let watts = [FULL, FULL - 3, 0, 5000, 13_713, FULL][i % 6];
        advance(&mut f, i as u64 * 11, watts);
        if i % 5 != 2 {
            let d = cursor.read(&f.plant, ORE, PLATE, &Reverse);
            verify(&mut mirror, &f.plant, d, ORE, PLATE);
        }
    }
}

#[test]
fn retained_baselines_gaps_replay_and_independent_readers() {
    fn owned<T: Clone + Send + Sync + 'static>() {}
    owned::<ProductionDelta>();
    check_gaps(ProductionCursor::default());
    check_gaps(ProductionCursor::deferred());
}

fn check_gaps(mut cursor: ProductionCursor) {
    let mut f = line();
    advance(&mut f, 3, FULL);
    let mut mirror = ProductionMirror::default();
    let first = cursor.read(&f.plant, ORE, PLATE, &Reverse);
    assert!(first.is_reset());
    assert!(mirror.apply(first.clone()));
    let duplicate = cursor.read(&f.plant, ORE, PLATE, &Reverse);
    assert_eq!(duplicate.revision(), first.revision());
    assert!(mirror.apply(duplicate));
    let mut other = ProductionCursor::default();
    assert!(!mirror.apply(other.read(&f.plant, ORE, PLATE, &Reverse)));

    advance(&mut f, 3, FULL - 20);
    let lost = cursor.read(&f.plant, ORE, PLATE, &Reverse);
    assert!(!lost.is_reset());
    assert!(!mirror.apply(cursor.read(&f.plant, ORE, PLATE, &Reverse)));
    advance(&mut f, 4, FULL - 20);
    assert!(!mirror.apply(cursor.read(&f.plant, ORE, PLATE, &Reverse)));
    assert_eq!(mirror.row(0).unwrap().energy_used, 60);
    cursor.reset();
    let reset = cursor.read(&f.plant, ORE, PLATE, &Reverse);
    assert!(reset.is_reset());
    verify(&mut mirror, &f.plant, reset, ORE, PLATE);
    assert!(!mirror.apply(lost));

    for t in 5..14 {
        advance(&mut f, t, if t % 2 == 0 { 0 } else { FULL });
        assert!(mirror.apply(cursor.read(&f.plant, ORE, PLATE, &Reverse)));
    }
    let mut old = ProductionMirror::default();
    assert!(old.apply(first));
    assert_eq!(old.row(N - 1).unwrap().energy_used, 60);
}

#[test]
fn deferred_reader_catches_up_after_unobserved_outages_and_restarts() {
    let mut f = line();
    let mut eager = ProductionCursor::default();
    let mut lazy = ProductionCursor::deferred();
    let mut live = ProductionMirror::default();
    let mut slow = ProductionMirror::default();
    for (t, power) in [
        (0, FULL),
        (11, FULL),
        (29, 0),
        (45, FULL),
        (82, 0),
        (93, FULL),
        (116, FULL),
    ] {
        advance(&mut f, t, power);
        let d = eager.read(&f.plant, ORE, PLATE, &Reverse);
        verify(&mut live, &f.plant, d, ORE, PLATE);
        if t == 0 || t >= 93 {
            let d = lazy.read(&f.plant, ORE, PLATE, &Reverse);
            assert_eq!(d.changed_rows(), if t == 116 { 0 } else { N });
            verify(&mut slow, &f.plant, d, ORE, PLATE);
            assert_eq!(slow.row(N - 1), live.row(N - 1));
            assert!(slow.row(N).is_none());
        }
    }
    // 两段停电分别覆盖 [11, 29) 和 [45, 82)，不能按最后的授权补算整段时间。
    assert_eq!(slow.row(0).unwrap().energy_used, (116 - 18 - 37) * 20);
}

#[test]
fn deferred_baseline_keeps_both_freight_counters_after_later_transfers() {
    let mut f = line_producing(ORE);
    let mut cargo = RegionalFreight::new(&f.plant, 11, 3).unwrap();
    cargo.connect(0, N - 1, ORE, 1).unwrap();
    let mut cursor = ProductionCursor::deferred();
    let mut mirror = ProductionMirror::default();
    let mut eager = ProductionCursor::default();
    let mut live = ProductionMirror::default();
    let mut retained = None;
    for t in [11, 22, 33, 44, 55, 66] {
        advance(&mut f, t, FULL);
        cargo.exchange(&mut f.plant).unwrap();
        let update = eager.read(&f.plant, ORE, ORE, &Reverse);
        verify(&mut live, &f.plant, update, ORE, ORE);
        if t == 11 {
            continue;
        }
        let d = cursor.read(&f.plant, ORE, ORE, &Reverse);
        if t == 22 {
            assert!(d.is_reset());
            retained = Some(d.clone());
        } else {
            assert_eq!(d.changed_rows(), 256 + 25);
        }
        verify(&mut mirror, &f.plant, d, ORE, ORE);
    }
    assert_eq!(cargo.delivered(), 15);
    let mut old = ProductionMirror::default();
    assert!(old.apply(retained.unwrap()));
    // 22 毫秒时，首台完工两批、发两包，末台刚开第一批、到一包。
    assert_eq!(old.row(0).unwrap().output, 200 - 6);
    assert_eq!(old.row(N - 1).unwrap().input, 100_000 - 100 + 3);
}

#[test]
fn fallback_for_item_changes_edits_exposed_handles_holes_and_rewinds() {
    check_fallback(ProductionCursor::default());
    check_fallback(ProductionCursor::deferred());
}

fn check_fallback(mut cursor: ProductionCursor) {
    let mut f = line();
    let mut mirror = ProductionMirror::default();
    let mut check = |p: &Plant, input, output| {
        let d = cursor.read(p, input, output, &Reverse);
        assert!(d.is_reset());
        verify(&mut mirror, p, d, input, output);
        mirror.row(257)
    };
    advance(&mut f, 135, FULL);
    check(&f.plant, ORE, PLATE);
    check(&f.plant, STONE, DUST);
    check(&f.plant, ORE, PLATE);
    f.plant.machine_mut(0).set_order(stamp(), 5, 1).unwrap();
    check(&f.plant, ORE, PLATE);
    let handle = f.plant.machine_handle(256).unwrap().upgrade().unwrap();
    handle.write().unwrap().cancel_order();
    check(&f.plant, ORE, PLATE);
    handle.write().unwrap().set_order(stamp(), 7, 0).unwrap();
    check(&f.plant, ORE, PLATE);
    f.plant.remove_machine(257).unwrap();
    assert!(check(&f.plant, ORE, PLATE).is_none());
    let mut earlier = line();
    advance(&mut earlier, 7, FULL);
    check(&earlier.plant, ORE, PLATE);
    let mut rewind = line();
    advance(&mut rewind, 2, FULL);
    check(&rewind.plant, ORE, PLATE);
    check(&plant(0), ORE, PLATE);
}
