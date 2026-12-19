//! 同一张环形电网每 50 游戏毫秒拆一条边或原位接回，含机器和线路全量读取。
//! cargo run --release --locked -p mw-headless --example ring_grid -- --steps 40
//! 可选 --machines 100000 --nodes 100000 --threads 1,2,4,8 --warmup 4 --limited --rebuild
//! --limited 限供 75%。--rebuild 每次用完整拓扑替换，其他逻辑与局部更新一致。
//! --topology 每次编辑后主动读取并验证拓扑，耗时计入 edit_ns 和 total_ns。
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod production_read;
mod ring_grid {
    pub(crate) mod incremental;
    pub(crate) mod layout;
}

use mw_headless::Pages;
use mw_machine::Plant;
use production_read::{mix, parallel_read, rows_sum, READ_PAGE};
use rayon::ThreadPoolBuilder;
use ring_grid::{incremental, layout::Layout};
use std::time::Instant;

const STEP_MS: u64 = 50;
const PAGE: usize = 512;

struct Options {
    machines: usize,
    nodes: usize,
    threads: Vec<usize>,
    steps: usize,
    warmup: usize,
    limited: bool,
    rebuild: bool,
    topology: bool,
}

impl Options {
    fn parse() -> Self {
        let mut machines = 100_000;
        let mut nodes = None;
        let mut threads = vec![1, 2, 4, 8];
        let (mut steps, mut warmup) = (40, 4);
        let (mut limited, mut rebuild, mut topology) = (false, false, false);
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            let mut value = || args.next().unwrap_or_else(|| panic!("{arg} 缺少参数"));
            match arg.as_str() {
                "--machines" => machines = value().parse().unwrap(),
                "--nodes" => nodes = Some(value().parse().unwrap()),
                "--steps" => steps = value().parse().unwrap(),
                "--warmup" => warmup = value().parse().unwrap(),
                "--threads" => threads = value().split(',').map(|s| s.parse().unwrap()).collect(),
                "--limited" => limited = true,
                "--rebuild" => rebuild = true,
                "--topology" => topology = true,
                _ => panic!("未知参数 {arg}"),
            }
        }
        assert!(threads.iter().all(|&n| n > 0));
        assert!(steps >= 2 && steps % 2 == 0 && warmup % 2 == 0);
        assert!(steps <= 4_000 && warmup <= 4_000 - steps);
        Self {
            machines,
            nodes: nodes.unwrap_or(machines),
            threads,
            steps,
            warmup,
            limited,
            rebuild,
            topology,
        }
    }
}

fn line_sum(plant: &Plant) -> u64 {
    let links = &plant.grid().spec().links;
    let used = &plant.flows().link_used;
    parallel_read(links.len(), |range| {
        range.fold(0, |sum, i| {
            let link = links[i];
            mix(sum, used[i], link.a as u32, link.b as u32, link.capacity)
        })
    })
}

struct Sample {
    index: usize,
    remove: bool,
    edit: u128,
    advance: u128,
    machines: u128,
    lines: u128,
    total: u128,
    sums: (u64, u64),
}

fn measure(plant: &mut Plant, layout: &Layout, step: usize, options: &Options) -> Sample {
    let index = layout.index(step / 2);
    let remove = step % 2 == 0;
    let target = plant.now_ms() + STEP_MS;
    let start = Instant::now();
    layout.edit(plant, index, remove, options.rebuild);
    if options.topology {
        let topology = std::hint::black_box(plant.grid().topology());
        assert_eq!(topology.segment_of.len(), options.nodes);
        let source_segment = topology.segment_of[0];
        assert!(topology.segment_of.iter().all(|&s| s == source_segment));
        assert_eq!(topology.segment_tier[source_segment], Some(7));
        assert_eq!(topology.source_status, [mw_power::TermStatus::Ok]);
    }
    let edited = Instant::now();
    let stats = plant.advance_parallel(target, &Pages, PAGE).unwrap();
    let advanced = Instant::now();
    let rows = plant.production_snapshot_parallel(1, 2, &Pages, READ_PAGE);
    let counters = rows_sum(&rows);
    let read = Instant::now();
    let lines = line_sum(plant);
    let end = Instant::now();

    // 计时外逐行核对解析解，核验期间只借用同一份只读生产视图。
    incremental::verify(stats, options.rebuild);
    layout.verify(plant, &rows, target, remove.then_some(index));
    Sample {
        index,
        remove,
        edit: (edited - start).as_nanos(),
        advance: (advanced - edited).as_nanos(),
        machines: (read - advanced).as_nanos(),
        lines: (end - read).as_nanos(),
        total: (end - start).as_nanos(),
        sums: (counters, lines),
    }
}

fn summary(threads: usize, phase: &str, samples: &[&Sample]) {
    let n = samples.len();
    let percentile = |field: fn(&Sample) -> u128, p: usize| {
        let mut ns = samples.iter().map(|s| field(s)).collect::<Vec<_>>();
        ns.sort_unstable();
        ns[(n * p).div_ceil(100) - 1]
    };
    println!(
        "summary threads={threads} phase={phase} n={n} edit_p50_ns={} advance_p50_ns={} \
         machines_p50_ns={} lines_p50_ns={} total_mean_ns={} total_p50_ns={} total_p95_ns={} total_max_ns={}",
        percentile(|s| s.edit, 50),
        percentile(|s| s.advance, 50),
        percentile(|s| s.machines, 50),
        percentile(|s| s.lines, 50),
        samples.iter().map(|s| s.total).sum::<u128>() / n as u128,
        percentile(|s| s.total, 50),
        percentile(|s| s.total, 95),
        percentile(|s| s.total, 100),
    );
}

fn run(options: &Options, threads: usize) -> Vec<(u64, u64)> {
    let pool = ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .unwrap();
    let layout = Layout::new(options.machines, options.nodes, options.limited);
    let start = Instant::now();
    let mut plant = layout.build();
    let setup = start.elapsed();
    pool.install(|| {
        let start = Instant::now();
        let stats = plant.advance_parallel(1, &Pages, PAGE).unwrap();
        let cold = start.elapsed();
        incremental::verify(stats, true);
        layout.verify(&plant, &plant.production_snapshot(1, 2), 1, None);
        println!(
            "case threads={threads} machines={} nodes={} limited={} rebuild={} warmup={} steps={} \
             setup_ns={} cold_ns={}{}",
            options.machines,
            options.nodes,
            options.limited,
            options.rebuild,
            options.warmup,
            options.steps,
            setup.as_nanos(),
            cold.as_nanos(),
            if options.topology {
                " topology=true"
            } else {
                ""
            },
        );
        for step in 0..options.warmup {
            measure(&mut plant, &layout, step, options);
        }
        let samples: Vec<_> = (0..options.steps)
            .map(|step| measure(&mut plant, &layout, step, options))
            .collect();
        for (step, s) in samples.iter().enumerate() {
            println!(
                "sample threads={threads} step={step} phase={} edge={} edit_ns={} advance_ns={} \
                 machines_ns={} lines_ns={} total_ns={} counters={:016x} flows={:016x}",
                if s.remove { "remove" } else { "insert" },
                s.index,
                s.edit,
                s.advance,
                s.machines,
                s.lines,
                s.total,
                s.sums.0,
                s.sums.1,
            );
        }
        summary(threads, "all", &samples.iter().collect::<Vec<_>>());
        for (phase, remove) in [("remove", true), ("insert", false)] {
            summary(
                threads,
                phase,
                &samples
                    .iter()
                    .filter(|s| s.remove == remove)
                    .collect::<Vec<_>>(),
            );
        }
        samples.iter().map(|s| s.sums).collect()
    })
}

fn main() {
    let options = Options::parse();
    let mut reference = None;
    for &threads in &options.threads {
        let trace = run(&options, threads);
        assert_eq!(reference.get_or_insert_with(|| trace.clone()), &trace);
    }
}

#[test]
fn odd_and_even_rings_match_rebuild_across_batch_boundaries() {
    for (nodes, limited) in [(9, true), (10, false), (10, true)] {
        let mut options = Options {
            machines: 47,
            nodes,
            threads: vec![1, 2],
            steps: 22,
            warmup: 2,
            limited,
            rebuild: false,
            topology: false,
        };
        let local = run(&options, 2);
        options.rebuild = true;
        assert_eq!(local, run(&options, 1));
        options.topology = true;
        assert_eq!(local, run(&options, 1));
        options.rebuild = false;
        assert_eq!(local, run(&options, 2));
    }
}
