//! 一万条物品线的推进耗时：休眠索引对逐线轮询。
//! cargo run --release --locked -p mw-mod-logistics --example links_bench
//! 参数：线数（默认 10000）、帧率（默认 60）、测量帧数（默认 300）、1 为快线（默认慢线）、
//! 1 为错开起点（默认所有线同时起步，同一毫秒到期）。

use mw_logistics::belt::{Line, Segment};
use mw_logistics::client::{ItemLink, Shared};
use mw_logistics::links::LinkSet;
use mw_logistics::pump::{Drive, Pump};
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::Stack;
use mw_power::PowerClient;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, RwLock};
use std::time::Instant;

fn build(
    count: usize,
    fast: bool,
    stagger: bool,
) -> (LinkSet, LinkSet, Vec<Shared<Chest>>, Vec<Shared<Chest>>) {
    let make = |polling: bool| {
        let chests: Vec<Shared<Chest>> = (0..count)
            .map(|i| {
                let mut c = Chest::new(8, 64);
                // 错开时，来源箱子按线号分 60 帧陆续补货。
                if !stagger {
                    c.give(Stack {
                        item: 1 + (i % 3) as u32,
                        count: 400,
                    });
                }
                Arc::new(RwLock::new(c))
            })
            .collect();
        let items: Vec<ItemLink> = (0..count)
            .map(|i| {
                let mut link = ItemLink {
                    line: Line::new(if fast {
                        vec![Segment::FAST, Segment::NORMAL, Segment::FAST]
                    } else {
                        vec![Segment::NORMAL; 3]
                    }),
                    pump: None,
                    motor: None,
                    src: chests[i].clone(),
                    dst: chests[(i + 1) % count].clone(),
                };
                // 约 1% 钟表泵，5% 限量，其余是普通无泵线。
                if i % 100 == 7 {
                    link.pump = Some(Pump::started(Drive::Clockwork { turns: 1_000 }, 0));
                } else if i % 20 == 3 {
                    link.line.limit = Some(300);
                }
                link
            })
            .collect();
        let set = if polling {
            LinkSet::polling(items, Vec::new())
        } else {
            LinkSet::new(items, Vec::new())
        };
        (set, chests)
    };
    let (a, ca) = make(false);
    let (b, cb) = make(true);
    (a, b, ca, cb)
}

fn digest(set: &mut LinkSet, chests: &[Shared<Chest>]) -> u64 {
    set.materialize();
    let mut h = DefaultHasher::new();
    for l in &set.items {
        format!("{:?}", l.line.capture()).hash(&mut h);
    }
    for c in chests {
        format!("{:?}", c.read().unwrap()).hash(&mut h);
    }
    h.finish()
}

fn run(
    set: &mut LinkSet,
    chests: &[Shared<Chest>],
    stagger: bool,
    hz: u64,
    frames: u64,
) -> (f64, f64, f64) {
    let dt = 1000 / hz;
    let mut now = 0;
    for frame in 0..60 {
        if stagger {
            for (i, c) in chests.iter().enumerate().filter(|(i, _)| i % 60 == frame) {
                c.write().unwrap().give(Stack {
                    item: 1 + (i % 3) as u32,
                    count: 400,
                });
            }
        }
        now += dt;
        set.deliver(now);
        set.step(now, &[]);
    }
    let mut ms = Vec::new();
    for _ in 0..frames {
        now += dt;
        let t = Instant::now();
        set.deliver(now);
        set.step(now, &[]);
        ms.push(t.elapsed().as_secs_f64() * 1e3);
    }
    let mean = ms.iter().sum::<f64>() / ms.len() as f64;
    ms.sort_by(f64::total_cmp);
    (mean, ms[ms.len() * 99 / 100], ms[ms.len() - 1])
}

fn main() {
    let arg = |n: usize, d: u64| {
        std::env::args()
            .nth(n)
            .and_then(|a| a.parse().ok())
            .unwrap_or(d)
    };
    let (count, hz, frames) = (arg(1, 10_000) as usize, arg(2, 60), arg(3, 300));
    let (mut sleeping, mut polling, ca, cb) = build(count, arg(4, 0) == 1, arg(5, 0) == 1);
    let s = run(&mut sleeping, &ca, arg(5, 0) == 1, hz, frames);
    let p = run(&mut polling, &cb, arg(5, 0) == 1, hz, frames);
    let (ds, dp) = (digest(&mut sleeping, &ca), digest(&mut polling, &cb));
    for (name, r, d) in [("polling", p, dp), ("sleeping", s, ds)] {
        println!(
            "mode={name} fast={} stagger={} lines={count} hz={hz} frames={frames} mean_ms={:.6} p99_ms={:.6} max_ms={:.6} digest={d:016x}",
            arg(4, 0) == 1,
            arg(5, 0) == 1,
            r.0, r.1, r.2
        );
    }
    assert_eq!(ds, dp, "状态摘要必须一致");
}
