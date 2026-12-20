//! 一万台设备共享一座电源和一百条支路。--read-all 将每帧读取全部生产计数纳入计时。
//! 建局、独立核账、绘制均在计时外。--audit-frames 将核账频率从每秒提高到每帧。
//! cargo run --release --locked -p mw-mod-machine --example shared_grid -- --threads 4
//! 省略参数依次对照旧串行与新 1/2/4/8 线程。--threads 0 单独跑旧串行。

use mw_machine::{register_machine_blocks, Inventory, Machine, Mode, Recipe};
use mw_mod_machine::Workshop;
use mw_power::{
    Grid, GridSpec, Link, LinkKind, LoadReq, Port, PowerClient, Source, SourceKind, Wait,
};
use mw_runtime::SimPool;
use mw_world::Registry;
use std::time::Instant;

const COUNT: usize = 10_000;
const BRANCHES: usize = 100;
const WATTS: u64 = 10;
const FULL: u64 = COUNT as u64 * WATTS;
const STOCK: u32 = 32;
const HZ: u64 = 60;
const FRAMES: u64 = 300;

fn port(node: usize, seq: u32) -> Port {
    Port {
        node,
        tier: 7,
        width: 5,
        seq,
    }
}

// 不同支路的批次分散完工，覆盖页内和跨页重排。
fn duration(id: usize) -> u64 {
    [980, 1120, 1270, 1450, 1590][id % 5]
}

// 保留同一万台和一百条支路，轮换 1/2/3 个槽，额外一台恒功率外设。
// 这里必须走完整排产，每帧仍要让外设读到自己的授权。
struct Pump;
impl PowerClient for Pump {
    fn requests(&self, _: u64) -> Vec<LoadReq> {
        vec![LoadReq {
            id: 0,
            port: port(1, COUNT as u32 + 1),
            min_tier: 0,
            demand: WATTS,
        }]
    }
    fn next_event_ms(&self, _: u64) -> Option<u64> {
        None
    }
    fn step(&mut self, _: u64, grants: &[u64]) {
        assert_eq!(grants, [WATTS]);
    }
}

fn workshop(mixed: bool) -> Workshop {
    let mut blocks = Registry::new();
    register_machine_blocks(&mut blocks).unwrap();
    let mut shop = Workshop::new(&blocks).unwrap();
    let plant = &mut shop.factory.plant;
    *plant.grid_mut() = Grid::new(GridSpec {
        nodes: BRANCHES + 1,
        links: (1..=BRANCHES)
            .map(|b| Link {
                a: 0,
                b,
                kind: LinkKind::Cable { rated_tier: 7 },
                capacity: FULL / BRANCHES as u64 * if mixed { 3 } else { 1 },
            })
            .collect(),
        sources: vec![Source {
            port: Port {
                width: if mixed { 12 } else { 5 },
                ..port(0, 0)
            },
            kind: SourceKind::Free,
            priority: 0,
            max_output: if mixed { 2 * FULL } else { FULL },
        }],
        stores: vec![],
    });
    for id in 0..COUNT {
        let mut m = Machine::new(
            7,
            if mixed { 1 + id % 3 } else { 1 },
            port(1 + id % BRANCHES, 1 + id as u32),
            Inventory::new(STOCK),
            Inventory::new(STOCK),
        );
        m.input.insert(1, STOCK);
        let recipe = Recipe {
            id: 1 + (id % 5) as u32,
            inputs: vec![(1, 1)],
            outputs: vec![(2, 1)],
            min_tier: 0,
            fluids: Default::default(),
            modes: vec![Mode {
                duration_ms: duration(id),
                power: WATTS,
            }],
        };
        m.set_order(recipe, STOCK.into(), 0).unwrap();
        plant.add_machine(m);
    }
    if mixed {
        plant.add_client(Box::new(Pump));
    }
    shop
}

fn mix(hash: &mut u64, value: u64) {
    for b in value.to_le_bytes() {
        *hash = (*hash ^ u64::from(b)).wrapping_mul(0x100000001b3);
    }
}

// 每秒全量读取，独立核算能量、原料与批次余量，并把中间结果累计到摘要。
fn audit(shop: &Workshop, power: u64, expected: u64, hash: &mut u64, mixed: bool) -> u64 {
    let plant = &shop.factory.plant;
    let flows = plant.flows();
    assert_eq!(flows.source_out, [power]);
    assert_eq!(flows.link_used.iter().sum::<u64>(), power);
    assert_eq!(flows.loads.iter().map(|l| l.granted).sum::<u64>(), power);
    assert_eq!(flows.loads.len(), if mixed { 2 * COUNT } else { COUNT });
    for &used in &flows.link_used {
        mix(hash, used);
    }
    for load in &flows.loads {
        assert!(matches!(load.wait, Wait::None | Wait::SourceShort));
        mix(hash, load.id as u64);
        mix(hash, load.granted);
        mix(hash, u64::from(load.wait == Wait::SourceShort));
    }
    let (mut energy, mut made) = (0, 0);
    for id in 0..COUNT {
        let m = plant.machine(id);
        let saved = m.capture();
        let remaining = m.input.count(1);
        let done = m.output.count(2);
        if mixed {
            assert_eq!(saved.batches.len(), 1 + id % 3);
        } else {
            assert!(saved.batches.len() <= 1);
        }
        assert_eq!(remaining + done + saved.batches.len() as u32, STOCK);
        assert_eq!(m.remaining_batches(), u64::from(remaining));
        let elapsed = saved.batches.iter().map(|b| b.progress_ms).sum::<u64>();
        assert!(saved.batches.iter().all(|b| b.progress_ms < duration(id)));
        assert_eq!(
            saved.energy_used,
            (u64::from(done) * duration(id) + elapsed) * WATTS
        );
        energy += saved.energy_used;
        made += u64::from(done);
        for v in [
            u64::from(remaining),
            u64::from(done),
            saved.next_seq,
            elapsed,
            saved.energy_used,
        ] {
            mix(hash, v);
        }
    }
    assert_eq!(energy, expected);
    made
}

fn run(
    threads: usize,
    shortage: bool,
    audit_frames: bool,
    read_all: bool,
    mixed: bool,
) -> Vec<u64> {
    let mut rows = Vec::new();
    let mut trace = Vec::new();
    let mut shop = workshop(mixed);
    let pool = (threads > 1).then(|| SimPool::new(threads).unwrap());
    let mut samples = Vec::with_capacity(FRAMES as usize);
    let mut hash = 0xcbf29ce484222325;
    let (mut last, mut energy, mut made) = (0, 0, 0);
    for frame in 0..HZ + FRAMES {
        // 每 250 毫秒切换一次，欠电阶段仅有七成供给。
        let power = if mixed {
            2 * FULL
        } else if shortage && frame / 15 % 2 == 1 {
            FULL * 7 / 10
        } else {
            FULL
        };
        let target = (frame + 1) * 1000 / HZ;
        let dt = target - shop.now_ms();
        let start = Instant::now();
        if power != last {
            shop.factory.plant.grid_mut().set_free_output(0, power);
            last = power;
        }
        if threads == 0 {
            shop.advance(dt).unwrap();
        } else {
            shop.advance_scheduled(dt, pool.as_ref(), |_| {}).unwrap();
        }
        if read_all {
            shop.read_production_into(1, 2, pool.as_ref(), &mut rows);
            std::hint::black_box(&rows);
        }
        let elapsed = start.elapsed().as_nanos() as u64;
        if frame >= HZ {
            samples.push(elapsed);
        }
        energy += dt * (power - if mixed { WATTS } else { 0 });
        assert_eq!(shop.now_ms(), target);
        if audit_frames || (frame + 1) % HZ == 0 {
            mix(&mut hash, target);
            made = audit(&shop, power, energy, &mut hash, mixed);
            if read_all {
                assert_eq!(rows.len(), COUNT);
                for (id, row) in rows.iter().enumerate() {
                    let m = shop.factory.plant.machine(id);
                    let state = m.capture();
                    assert_eq!(
                        *row,
                        mw_machine::ProductionRow {
                            id,
                            input: m.input.count(1),
                            output: m.output.count(2),
                            remaining_batches: m.remaining_batches(),
                            energy_used: state.energy_used,
                            next_seq: state.next_seq,
                        }
                    );
                }
            }
            trace.push(hash);
        }
    }
    samples.sort_unstable();
    let avg = samples.iter().sum::<u64>() as f64 / samples.len() as f64;
    let p99 = samples[(samples.len() * 99).div_ceil(100) - 1];
    let max = samples.last().unwrap();
    let scenario = if mixed {
        "mixed"
    } else if shortage {
        "cycling"
    } else {
        "stable"
    };
    println!("scenario={scenario} threads={threads} read_all={read_all} machines={COUNT} hz={HZ} warmup={HZ} frames={FRAMES} mean_ms={:.6} p99_ms={:.6} max_ms={:.6} energy={energy} produced={made} digest={hash:016x} checkpoints={}",
        avg / 1e6, p99 as f64 / 1e6, *max as f64 / 1e6, trace.len());
    trace
}

fn main() {
    let mut args: Vec<_> = std::env::args().skip(1).collect();
    let audit_frames = args.iter().any(|s| s == "--audit-frames");
    let read_all = args.iter().any(|s| s == "--read-all");
    let mixed = args.iter().any(|s| s == "--mixed");
    args.retain(|s| s != "--audit-frames" && s != "--read-all" && s != "--mixed");
    let counts = match args.as_slice() {
        [] => vec![0, 1, 2, 4, 8],
        [key] if key == "--scheduled" => vec![1, 2, 4, 8],
        [key, n] if key == "--threads" => vec![n.parse::<usize>().expect("线程数须为非负整数")],
        _ => panic!(
            "用法：shared_grid [--threads N | --scheduled] [--audit-frames] [--read-all] [--mixed]"
        ),
    };
    for shortage in [false, true].into_iter().take(if mixed { 1 } else { 2 }) {
        let mut expected = None;
        for &threads in &counts {
            let trace = run(threads, shortage, audit_frames, read_all, mixed);
            let reference = expected.get_or_insert_with(|| trace.clone());
            for (i, digest) in trace.iter().enumerate() {
                assert_eq!(reference[i], *digest, "threads={threads}, checkpoint={i}");
            }
        }
    }
}
