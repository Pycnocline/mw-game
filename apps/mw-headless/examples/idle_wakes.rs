//! 据点唤醒与调度台寻路的规模曲线：大量待唤醒据点时每步耗时，大量调度台共看一张物流图时每秒耗时。
//! cargo run --release --locked -p mw-headless --example idle_wakes -- settle 10000
//! cargo run --release --locked -p mw-headless --example idle_wakes -- desks 1000 2000
#![deny(missing_docs)]
#![forbid(unsafe_code)]

use mw_mod_automation::{AutomationSnapshot, Connected, Desk, Lane, Lanes, AUTOMATION_ID};
use mw_mod_logistics::{LogisticsModule, LogisticsSnapshot, LOGISTICS_ID};
use mw_mod_settle::{SettleModule, SettleSnapshot, SETTLE_ID};
use mw_runtime::sites::Sampler;
use mw_runtime::{ModuleSet, RawCmd, World, WorldConfig};
use mw_world::BlockPos;
use std::time::{Duration, Instant};

fn cell(p: BlockPos) -> [i32; 3] {
    [p.x, p.y, p.z]
}

/// 箱里 `item` 的现有数量与还能放进的数量；没有这个箱子时为空。
fn count(view: &LogisticsSnapshot, at: BlockPos, item: u32) -> Option<(u32, u32)> {
    let index = view.chests.binary_search_by_key(&at, |c| c.pos).ok()?;
    Some(view.chests[index].count_room(item))
}

/// 每个调度台系统一个读取函数，全部调度台共用一张运输图。
fn observer() -> Sampler<Desk> {
    let mut lanes = Lanes::default();
    Box::new(move |desk, ctx| {
        let Some(binding) = desk.binding() else {
            return false;
        };
        let Some((revision, view)) = ctx.read::<LogisticsSnapshot>(LOGISTICS_ID) else {
            return desk.observe(None, &mut lanes, |_| 0);
        };
        let ([x, y, z], item) = (binding.to, binding.item);
        let stock = count(view, BlockPos::new(x, y, z), item).map(|p| p.0);
        if stock.is_none() {
            return desk.observe(None, &mut lanes, |_| 0);
        }
        let lines = view.lines.iter().map(|line| Lane {
            from: cell(line.from),
            to: cell(line.to),
            ms: line.ms,
        });
        lanes.refresh(ctx.now_ms(), revision, lines);
        desk.observe(stock, &mut lanes, |i| {
            let line = &view.lines[i];
            if line.whitelist.is_empty() || line.whitelist.contains(&item) {
                line.room.min(count(view, line.to, item).map_or(0, |p| p.1))
            } else {
                0
            }
        })
    })
}

fn build(add: impl FnOnce(&mut ModuleSet)) -> World {
    let mut set = ModuleSet::new();
    add(&mut set);
    set.build(WorldConfig {
        threads: 1,
        ..Default::default()
    })
    .unwrap()
}

fn submit(w: &mut World, op: &mut u64, target: &str, text: String) {
    *op += 1;
    w.submit(RawCmd {
        target: target.into(),
        player: 1,
        op: *op,
        expected_revision: w.revision(target).unwrap(),
        payload: text.into_bytes(),
    })
    .unwrap();
}

fn report(what: &str, unit: &str, mut times: Vec<Duration>) {
    times.sort();
    let q = |q: f64| times[((times.len() - 1) as f64 * q) as usize].as_secs_f64() * 1e6;
    println!(
        "{what} 每{unit}微秒 P50={:.1} P99={:.1} 最大={:.1}",
        q(0.5),
        q(0.99),
        q(1.0)
    );
}

/// `n` 个据点都在一小时后唤醒，另有四百个据点依次每步到期一个，系统每步都要找下一个最早时刻。
fn settle(n: u32) {
    let mut w = build(|s| {
        s.add(SettleModule::default());
    });
    let mut op = 0;
    let soon = (1..=400).map(|i| (n + i, u64::from(i) * 50));
    let late = (1..=n).map(|i| (i, 3_600_000 + u64::from(i)));
    for (base, at) in soon.chain(late) {
        submit(&mut w, &mut op, SETTLE_ID, format!("schedule {base} {at}"));
    }
    let mut times = Vec::new();
    for _ in 0..400 {
        let t = Instant::now();
        w.advance(50).unwrap();
        times.push(t.elapsed());
    }
    let (_, view) = w.snapshot::<SettleSnapshot>().unwrap();
    assert_eq!(
        (view.pending_wakeups, view.due_dispatched),
        (n as usize, 400)
    );
    report(&format!("settle n={n}"), "步", times);
}

/// 一条 `lines` 段的箱链；`desks` 个调度台各看一段路线。`busy` 时每秒往链头添货，让物流每秒都有变化。
fn desks(desks: usize, lines: usize, busy: bool) {
    let mut w = build(|s| {
        s.add(LogisticsModule).add(Connected(observer));
    });
    let mut op = 0;
    for x in 0..=lines {
        submit(
            &mut w,
            &mut op,
            LOGISTICS_ID,
            format!("chest_add {x} 0 0 8 64"),
        );
    }
    for x in 0..lines {
        let next = x + 1;
        submit(
            &mut w,
            &mut op,
            LOGISTICS_ID,
            format!("link_item {x} 0 0 {next} 0 0 1 1"),
        );
    }
    for i in 0..desks {
        let from = i % lines;
        for text in [
            format!("place {i} 1 0 1 1"),
            format!("watch {i} 1 0 base:coal 5"),
            format!("bind {i} 1 0 base:coal 3 {from} 0 0 {lines} 0 0 4"),
        ] {
            submit(&mut w, &mut op, AUTOMATION_ID, text);
        }
    }
    let mut times = Vec::new();
    for _ in 0..20 {
        if busy {
            submit(&mut w, &mut op, LOGISTICS_ID, "chest_put 0 0 0 3 4".into());
        }
        let t = Instant::now();
        w.advance(1_000).unwrap();
        times.push(t.elapsed());
    }
    let (_, view) = w.snapshot::<AutomationSnapshot>().unwrap();
    assert_eq!(view.len(), desks);
    println!("digest={:016x}", w.digest());
    let kind = if busy { "有货在走" } else { "静止" };
    report(&format!("desks={desks} lines={lines} {kind}"), "秒", times);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let num = |i: usize, d: usize| args.get(i).map_or(d, |s| s.parse().unwrap());
    match args.first().map(String::as_str) {
        Some("settle") => settle(num(1, 10_000) as u32),
        Some("desks") => {
            for busy in [false, true] {
                desks(num(1, 100), num(2, 1_000), busy);
            }
        }
        _ => panic!("用法：settle <据点数> 或 desks <调度台数> <线路数>"),
    }
}
