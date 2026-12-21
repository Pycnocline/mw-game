//! 大量流体线的推进耗时。按真实驱动的次序调用：排单前结算、求解、再走到最近的事件。
//! cargo run --release --locked -p mw-mod-logistics --example fluid_bench
//! 参数：线数（默认 50000）、测量帧数（默认 300）。
//!
//! 场景：`idle` 空线空源；`stuck` 整条线灌满、下游已满；`mixed` 每 100 条里 1 条在流动，
//! 其余灌满；`flow` 全部流动。固定输入，没有随机数。`calls` 是客户端被唤醒的次数。
//! `system_*` 走底座的物流系统，每步 50 毫秒。

use mw_logistics::client::{FluidLink, Shared};
use mw_logistics::fluid::{FluidLine, FluidSegment};
use mw_logistics::links::LinkSet;
use mw_logistics::store::Tank;
use mw_mod_logistics::{LogisticsModule, LogisticsSnapshot, LOGISTICS_ID};
use mw_power::PowerClient;
use mw_runtime::{ModuleSet, RawCmd, WorldConfig};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, RwLock};
use std::time::Instant;

const FRAME_MS: u64 = 16;
const WARMUP: u64 = 300;

fn tank(capacity: u32, amount: u32) -> Shared<Tank> {
    let mut t = Tank::new(capacity);
    t.fill(1, amount).unwrap();
    Arc::new(RwLock::new(t))
}

/// 返回每条线的源、目标存量与目标容量。
fn stock(scene: &str, i: usize) -> (u32, u32) {
    match scene {
        "idle" => (0, 1_000_000),
        "stuck" => (100_000, 0),
        "mixed" if i % 100 != 7 => (100_000, 0),
        _ => (900_000, 1_000_000),
    }
}

fn report(name: &str, lines: usize, frames: u64, calls: u64, ms: &mut [f64], digest: u64) {
    let mean = ms.iter().sum::<f64>() / ms.len() as f64;
    ms.sort_by(f64::total_cmp);
    println!(
        "scene={name} lines={lines} frames={frames} calls={calls} mean_ms={mean:.6} p50_ms={:.6} p99_ms={:.6} max_ms={:.6} digest={digest:016x}",
        ms[ms.len() / 2],
        ms[ms.len() * 99 / 100],
        ms[ms.len() - 1]
    );
}

fn client(scene: &str, count: usize, frames: u64) {
    let mut tanks = Vec::new();
    let lines = (0..count)
        .map(|i| {
            let (have, room) = stock(scene, i);
            let (src, dst) = (tank(1_000_000, have), tank(room, 0));
            tanks.push((src.clone(), dst.clone()));
            FluidLink {
                line: FluidLine::new(vec![FluidSegment::tier(0); 4]),
                src,
                dst,
            }
        })
        .collect();
    let mut set = LinkSet::new(Vec::new(), lines);
    let (mut now, mut calls, mut ms) = (0u64, 0u64, Vec::new());
    for frame in 0..WARMUP + frames {
        let end = now + FRAME_MS;
        let t = Instant::now();
        let mut n = 0;
        loop {
            set.deliver(now);
            set.step(now, &[]);
            n += 1;
            if now == end {
                break;
            }
            now = set.next_event_ms(now).map_or(end, |t| t.min(end));
            set.deliver(now);
        }
        if frame >= WARMUP {
            ms.push(t.elapsed().as_secs_f64() * 1e3);
            calls += n;
        }
    }
    set.materialize();
    let mut h = DefaultHasher::new();
    for l in &set.fluids {
        format!("{:?}", l.line.capture()).hash(&mut h);
    }
    for (a, b) in &tanks {
        a.read().unwrap().contents().hash(&mut h);
        b.read().unwrap().contents().hash(&mut h);
    }
    report(scene, count, frames, calls, &mut ms, h.finish());
}

fn system(scene: &str, count: usize, frames: u64) {
    let mut modules = ModuleSet::new();
    modules.add(LogisticsModule);
    let mut world = modules
        .build(WorldConfig {
            threads: 1,
            ..Default::default()
        })
        .unwrap();
    let mut op = 0;
    let mut submit = |world: &mut mw_runtime::World, text: String| {
        op += 1;
        world
            .submit(RawCmd {
                player: 1,
                op,
                expected_revision: world.revision(LOGISTICS_ID).unwrap(),
                target: LOGISTICS_ID.into(),
                payload: text.into_bytes(),
            })
            .unwrap();
    };
    for i in 0..count {
        let (have, room) = stock(scene, i);
        submit(&mut world, format!("tank_add {i} 0 0 1000000"));
        submit(&mut world, format!("tank_add {i} 9 0 {}", room.max(1)));
        if have > 0 {
            submit(&mut world, format!("tank_fill {i} 0 0 1 {have}"));
        }
        submit(&mut world, format!("link_fluid {i} 0 0 {i} 9 0 4 0"));
    }
    let mut ms = Vec::new();
    for frame in 0..WARMUP + frames {
        let t = Instant::now();
        world.advance(50).unwrap();
        if frame >= WARMUP {
            ms.push(t.elapsed().as_secs_f64() * 1e3);
        }
    }
    let (_, view) = world.snapshot::<LogisticsSnapshot>().unwrap();
    assert_eq!(view.fluid_link_count, count);
    let name = format!("system_{scene}");
    report(&name, count, frames, frames, &mut ms, world.digest());
}

fn main() {
    let arg = |n: usize, d: u64| {
        std::env::args()
            .nth(n)
            .and_then(|a| a.parse().ok())
            .unwrap_or(d)
    };
    let (count, frames) = (arg(1, 50_000) as usize, arg(2, 300));
    for scene in ["idle", "stuck", "mixed", "flow"] {
        client(scene, count, frames);
    }
    for scene in ["mixed", "flow"] {
        system(scene, count.min(10_000), frames);
    }
}
