//! 制作引擎的两组场景：大量任务同时推进，以及长时间连续下单。

use std::time::Instant;

use mw_vault::card::{Amount, Card, CardBook, CardKind};
use mw_vault::engine::Engine;
use mw_vault::media::{Limits, Medium, Store};
use mw_vault::plan::{FirstMaker, Request};
use mw_vault::processor::Processor;
use mw_vault::vault::Vault;

const ITEM: Medium = Medium::Item;

fn rss_kib() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            let line = s.lines().find(|l| l.starts_with("VmRSS"))?;
            line.split_whitespace().nth(1)?.parse().ok()
        })
        .unwrap_or(0)
}

fn book(machines: u32) -> CardBook {
    let mut b = CardBook::new();
    for m in 0..machines {
        b.add(Card {
            id: m,
            kind: CardKind::Process,
            priority: 0,
            inputs: vec![Amount::item(1, 1)],
            outputs: vec![Amount::item(1_000 + m, 1)],
            duration_ms: 1_000 + u64::from(m) * 7,
            machine: Some(m),
            maybe: Vec::new(),
        });
    }
    b
}

fn big_vault() -> Vault {
    let mut v = Vault::new();
    let limits = Limits {
        kinds: u32::MAX,
        total: u64::MAX,
    };
    let mut d = Store::new(ITEM, limits);
    d.insert(1, 1 << 40);
    v.add_disk(1, d);
    v
}

fn order(e: &mut Engine, v: &mut Vault, op: u64, machine: u32, qty: u64) {
    let want = [Request {
        medium: ITEM,
        key: 1_000 + machine,
        qty,
    }];
    let cpu = Processor::from_tiers(&[4], &[3]);
    e.submit(op, v, &want, &FirstMaker, cpu).unwrap();
}

/// 同时进行的任务平分到 256 台机器，推进到全部完工。
pub fn jobs(count: usize) {
    let mut e = Engine::new(book(256));
    let mut v = big_vault();
    let t = Instant::now();
    for op in 0..count as u64 {
        order(&mut e, &mut v, op, (op % 256) as u32, 4);
    }
    let submit = t.elapsed();
    let t = Instant::now();
    e.advance(1 << 40, &mut v);
    let run = t.elapsed();
    let made: u64 = (0..256).map(|m| v.total(ITEM, 1_000 + m)).sum();
    assert_eq!(made, count as u64 * 4);
    println!(
        "jobs           规模={count:<7} 下单={:>9.2}ms 推进={:>9.2}ms",
        submit.as_secs_f64() * 1e3,
        run.as_secs_f64() * 1e3
    );
}

/// 连续下单并完工，看常驻内存是否随任务总数增长。
pub fn soak(count: usize) {
    let mut e = Engine::new(book(8));
    let mut v = big_vault();
    for op in 0..count as u64 {
        order(&mut e, &mut v, op, (op % 8) as u32, 1);
        e.advance((op + 1) * 2_000, &mut v);
        if (op + 1) % (count as u64 / 8).max(1) == 0 {
            println!("soak           任务={:<8} VmRSS={} KiB", op + 1, rss_kib());
        }
    }
}
