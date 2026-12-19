//! 八个独立工厂合计十万台机器。对比同一线程池内逐网调度与跨网联合调度。
//! cargo run --release --locked -p mw-headless --example production_networks -- --help
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod production_read;
use mw_power::PageExecutor;

use mw_headless::Pages;
use mw_machine::{Inventory, Machine, MachineView, Mode, Plant, Recipe};
use mw_power::{FlowAllocator, Grid, GridSpec, Link, LinkKind, Port, Source, SourceKind};
use rayon::{ThreadPool, ThreadPoolBuilder};
use std::time::Instant;

const SIZES: [usize; 8] = [5_000, 40_000, 1_000, 15_000, 7_000, 20_000, 2_000, 10_000];
const PERIODS: [u64; 8] = [500, 1000, 700, 1500, 1100, 800, 2000, 900];
const FUEL: u64 = 150_000_000_000;
const POWER: u64 = 20;
const TARGET: u64 = 25_500;
const PAGE: usize = 512;

fn powered(net: usize) -> usize {
    if net % 2 == 0 {
        SIZES[net]
    } else {
        SIZES[net] * 3 / 4
    }
}

fn build(net: usize) -> Plant {
    let branches = SIZES[net] / 1000;
    let source = Source {
        port: Port {
            node: 0,
            tier: 7,
            width: 100,
            seq: 0,
        },
        priority: 0,
        max_output: powered(net) as u64 * POWER,
        kind: SourceKind::Fuel,
    };
    let links = (1..=branches)
        .map(|b| Link {
            a: 0,
            b,
            capacity: 81_000,
            kind: LinkKind::Cable { rated_tier: 7 },
        })
        .collect();
    let mut grid = Grid::new(GridSpec {
        nodes: branches + 1,
        links,
        sources: vec![source],
        stores: vec![],
    });
    grid.add_fuel(0, FUEL);
    let mut plant = Plant::new(grid, Box::new(FlowAllocator));
    let recipe = Recipe {
        id: 1,
        min_tier: 1,
        inputs: vec![(1, 2)],
        outputs: vec![(2, 1)],
        fluids: Default::default(),
        modes: vec![Mode {
            duration_ms: PERIODS[net],
            power: POWER,
        }],
    };
    for id in 0..SIZES[net] {
        let port = Port {
            node: 1 + id / 1000,
            tier: 7,
            width: 1,
            seq: id as u32 + 1,
        };
        let mut m = Machine::new(7, 1, port, Inventory::new(200), Inventory::new(200));
        m.input.insert(1, 120);
        m.set_order(recipe.clone(), 60, 0).unwrap();
        plant.add_machine(m);
    }
    plant
}

fn build_all() -> Vec<Plant> {
    (0..SIZES.len()).map(build).collect()
}

// 目标时刻每台获电设备都未用完原料。按完成数和刚开工的一批独立推导。
fn verify(plants: &[Plant]) -> u64 {
    assert_eq!(plants.len(), SIZES.len());
    let mut expected = 0;
    for (net, p) in plants.iter().enumerate() {
        let granted = powered(net);
        let watts = granted as u64 * POWER;
        assert_eq!(p.now_ms(), TARGET);
        assert_eq!(p.grid().fuel(0), FUEL - watts * TARGET);
        assert_eq!(p.flows().source_out, [watts]);
        assert_eq!(p.flows().link_used.len(), SIZES[net] / 1000);
        for (branch, &load) in p.flows().link_used.iter().enumerate() {
            let running = granted.saturating_sub(branch * 1000).min(1000);
            assert_eq!(load, running as u64 * POWER);
        }
        let rows = p.production_snapshot(1, 2);
        assert_eq!(rows.len(), SIZES[net]);
        for (id, row) in rows.iter().enumerate() {
            let on = u64::from(id < granted);
            let done = on * (TARGET / PERIODS[net]);
            let starts = done + on;
            assert_eq!(row.id, id);
            assert_eq!(row.input, 120 - 2 * starts as u32);
            assert_eq!(row.output, done as u32);
            assert_eq!(row.energy_used, on * TARGET * POWER);
            assert_eq!(row.remaining_batches, 60 - starts);
            assert_eq!(row.next_seq, starts);
            expected = production_read::mix(
                expected,
                on * TARGET * POWER,
                120 - 2 * starts as u32,
                done as u32,
                60 - starts,
            );
        }
        for id in [0, granted - 1, SIZES[net] - 1] {
            let m = p.machine(id);
            let progress = (id < granted).then_some(TARGET % PERIODS[net]);
            assert_eq!(m.batches().first().map(|b| b.progress_ms), progress);
            assert_eq!(m.output.reserved(2), u32::from(id < granted));
        }
    }
    expected
}

struct Timing {
    advance: u128,
    scan: u128,
    total: u128,
    checksum: u64,
}

fn measure(pool: &ThreadPool, joint: bool, cold: bool, reference: Option<&[Plant]>) -> Timing {
    let mut plants = build_all();
    let (timing, outcomes) = pool.install(|| {
        // 两组相同的注册和预推进。热测只比较已建立区间上的调度成本。
        if !cold {
            for p in &mut plants {
                p.advance_parallel(1, &Pages, PAGE).unwrap();
            }
        }
        let before = Instant::now();
        let results = if joint {
            Plant::advance_networks(&mut plants, TARGET, &Pages, PAGE)
        } else {
            plants
                .iter_mut()
                .map(|p| p.advance_parallel(TARGET, &Pages, PAGE))
                .collect()
        };
        let advance = before.elapsed().as_nanos();
        let checksum = production_read::join(Pages.generate(plants.len(), 1, |i| {
            let rows =
                plants[i].production_snapshot_parallel(1, 2, &Pages, production_read::READ_PAGE);
            (rows.len(), production_read::rows_sum(&rows))
        }));
        let total = before.elapsed().as_nanos();
        (
            Timing {
                advance,
                scan: total - advance,
                total,
                checksum,
            },
            results,
        )
    });
    assert_eq!(outcomes.len(), SIZES.len());
    for result in outcomes {
        let stats = result.unwrap();
        assert_eq!(stats.fallback_solves, 0);
        assert_eq!(stats.star_solves, u64::from(cold));
        assert_eq!(stats.dense_steps, u64::from(!cold));
    }
    // 计时结束后逐行串行核对独立预期，并检查并行扫描的顺序与内容。
    assert_eq!(timing.checksum, verify(&plants));
    if let Some(reference) = reference {
        for (i, (actual, expected)) in plants.iter().zip(reference).enumerate() {
            assert_eq!(actual.flows(), expected.flows());
            for id in 0..SIZES[i] {
                assert!(
                    *actual.machine(id) == *expected.machine(id),
                    "network {i}, machine {id}"
                );
            }
        }
    }
    timing
}

fn median(samples: &[Timing], field: fn(&Timing) -> u128) -> f64 {
    let mut times: Vec<_> = samples.iter().map(field).collect();
    times.sort_unstable();
    let n = times.len();
    (times[(n - 1) / 2] + times[n / 2]) as f64 * 0.5
}

fn main() {
    let (mut rounds, mut cold, mut events) = (5_usize, false, false);
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--rounds" => rounds = args.next().unwrap().parse().unwrap(),
            "--cold" => cold = true,
            "--events" => events = true,
            "--help" | "-h" => {
                println!("production_networks [--rounds 5] [--cold] [--events]");
                println!("默认从 1 ms 已建区间起算。--cold 从 0 ms 首次配电起算。");
                println!(
                    "两组均在原线程池并行读取所有网络。总时间含推进、取快照、逐行扫描和有序归并。"
                );
                println!(
                    "--events 额外用逐事件算法核对所有网络。注册和串行快照核对均不计入推进时间。"
                );
                return;
            }
            _ => panic!("unknown option {flag}"),
        }
    }
    assert!(rounds > 0);
    println!(
        "networks={} machines={} start_ms={} target_ms={TARGET} rounds={rounds} warmups=2",
        SIZES.len(),
        SIZES.iter().sum::<usize>(),
        u64::from(!cold),
    );
    let reference = events.then(|| {
        let mut plants = build_all();
        for p in &mut plants {
            if !cold {
                p.advance_to(1).unwrap();
            }
            p.advance_to(TARGET).unwrap();
        }
        println!("event_check=passed checksum={}", verify(&plants));
        plants
    });
    let threads = [1, 2, 4, 8];
    let pools = threads.map(|workers| {
        ThreadPoolBuilder::new()
            .num_threads(workers)
            .build()
            .unwrap()
    });
    let mut samples: [[Vec<Timing>; 2]; 4] = Default::default();
    // 交替测量方向。每两个相邻轮次调换逐网和联合的先后次序。
    for round in 1..=rounds + 2 {
        for i in 0..threads.len() {
            let index = if round % 2 == 0 {
                threads.len() - 1 - i
            } else {
                i
            };
            let workers = threads[index];
            let first = round % 2 == 0;
            for joint in [first, !first] {
                let timing = measure(&pools[index], joint, cold, reference.as_deref());
                if round > 2 {
                    println!(
                        "threads={workers} round={} joint={joint} ns={} scan_ns={} advance_scan_ns={} checksum={}",
                        round-2,timing.advance, timing.scan, timing.total, timing.checksum
                    );
                    samples[index][usize::from(joint)].push(timing);
                }
            }
        }
    }
    for (workers, times) in threads.into_iter().zip(samples) {
        let [serial, joint] = times.each_ref().map(|s| median(s, |t| t.advance));
        let [serial_scan, joint_scan] = times.each_ref().map(|s| median(s, |t| t.scan));
        let [serial_total, joint_total] = times.each_ref().map(|s| median(s, |t| t.total));
        println!(
            "summary threads={workers} sequential_networks_ns={serial} joint_ns={joint} ratio={:.3} sequential_scan_ns={serial_scan} joint_scan_ns={joint_scan} sequential_advance_scan_ns={serial_total} joint_advance_scan_ns={joint_total} total_ratio={:.3}",
            serial / joint, serial_total / joint_total
        );
    }
}
