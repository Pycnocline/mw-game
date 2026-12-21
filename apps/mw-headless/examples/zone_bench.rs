//! 排队核心的开销。`cargo run --release -p mw-headless --example zone_bench`
use mw_zone::*;
use std::time::Instant;

const DEVICES: u64 = 100_000;
const TICKS: u64 = 2_000;

fn run(name: &str, zones: u32, per_tick: u64, units: u32) {
    let mut s = Scheduler::new();
    for z in 0..zones {
        let cap = Capacity {
            units,
            per_request: 4,
            slots: 2,
        };
        s.set_zone(ZoneId(z), cap);
    }
    s.set_boundaries(
        (0..zones)
            .filter(|_| zones > 1)
            .map(|z| Boundary {
                a: ZoneId(z),
                b: ZoneId((z + 1) % zones),
                units: 6,
                open: true,
            })
            .collect(),
    );
    let (mut seed, mut done) = (0x9e37_79b9_7f4a_7c15_u64, Vec::new());
    let (mut times, mut ticks, mut total) = (Vec::new(), Vec::new(), 0_usize);
    for tick in 1..=TICKS {
        let start = Instant::now();
        for _ in 0..per_tick {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let device = seed % DEVICES;
            // 四分之一的分区吃掉大部分请求，借用才会发生。
            let skew = if seed & 3 == 0 { 1 } else { 4 };
            let zone = (device % u64::from(zones)) as u32 / skew;
            let class = [Priority::Protected, Priority::Normal, Priority::Background]
                [(seed >> 40) as usize % 3];
            let request = Request {
                key: device,
                cost: 1 + (seed >> 50) as u32 % 3,
                class,
                slot: false,
            };
            s.submit(ZoneId(zone), request);
        }
        done.clear();
        let mid = Instant::now();
        s.advance(tick * TICK_MS, &mut done);
        times.push(start.elapsed().as_nanos() as f64 / 1_000.0);
        ticks.push(mid.elapsed().as_nanos() as f64 / 1_000.0);
        total += done.len();
    }
    times.sort_by(f64::total_cmp);
    ticks.sort_by(f64::total_cmp);
    let at = |v: &[f64], p: usize| v[v.len() * p / 100];
    println!(
        "{name},{zones},{per_tick},{:.2},{:.2},{:.2},{:.2},{total}",
        at(&times, 50),
        at(&times, 99),
        at(&ticks, 50),
        at(&ticks, 99)
    );
}

fn main() {
    println!("scene,zones,new_per_tick,p50_us,p99_us,advance_p50_us,advance_p99_us,done");
    run("idle", 1000, 0, 8);
    run("light", 1000, 100, 8);
    run("busy", 1000, 2_000, 8);
    run("saturated", 1000, 10_000, 8);
    run("one_zone", 1, 100, 256);
}
