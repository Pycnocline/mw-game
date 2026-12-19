//! 跨区块多电源环网，真实拆除和放回整格电缆。每步推进 50 游戏毫秒并全读机器和线路。
//! cargo run --release --locked -p mw-headless --example cable_blocks -- --steps 40
//! --sectors 100 --threads 1,2,4,8 --warmup 4。每区 1,000 台和一台燃料机。
//! --limited 仅给前 75% 的燃料机加油。--rebuild 强制每次全量接线。
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod cable_blocks {
    pub(crate) mod checks;
    pub(crate) mod layout;
}
mod production_read;

use cable_blocks::{checks, layout::Site};
use mw_headless::Pages;
use production_read::{rows_sum, READ_PAGE};
use rayon::ThreadPoolBuilder;
use std::time::Instant;

const STEP_MS: u64 = 50;

struct Options {
    sectors: usize,
    threads: Vec<usize>,
    steps: usize,
    warmup: usize,
    limited: bool,
    rebuild: bool,
}

impl Options {
    fn parse() -> Self {
        let mut sectors = 100;
        let mut threads = vec![1, 2, 4, 8];
        let (mut steps, mut warmup) = (40, 4);
        let (mut limited, mut rebuild) = (false, false);
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            let mut value = || args.next().unwrap_or_else(|| panic!("{arg} 缺少参数"));
            match arg.as_str() {
                "--sectors" => sectors = value().parse().unwrap(),
                "--steps" => steps = value().parse().unwrap(),
                "--warmup" => warmup = value().parse().unwrap(),
                "--threads" => threads = value().split(',').map(|s| s.parse().unwrap()).collect(),
                "--limited" => limited = true,
                "--rebuild" => rebuild = true,
                _ => panic!("未知参数 {arg}"),
            }
        }
        assert!(threads.iter().all(|&n| n > 0));
        assert!(steps >= 2 && steps % 2 == 0 && warmup % 2 == 0);
        assert!(steps <= 4_000 && warmup <= 4_000 - steps);
        Self {
            sectors,
            threads,
            steps,
            warmup,
            limited,
            rebuild,
        }
    }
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

fn measure(site: &mut Site, step: usize, rebuild: bool) -> Sample {
    let index = site.cut(step / 2);
    let remove = step % 2 == 0;
    let cut = remove.then_some(index);
    let target = site.factory.plant.now_ms() + STEP_MS;
    let start = Instant::now();
    site.edit(index, remove, rebuild);
    let edited = Instant::now();
    let stats = site
        .factory
        .plant
        .advance_parallel(target, &Pages, READ_PAGE)
        .unwrap();
    let advanced = Instant::now();
    let rows = site
        .factory
        .plant
        .production_snapshot_parallel(1, 2, &Pages, READ_PAGE);
    let counters = rows_sum(&rows);
    let read = Instant::now();
    let lines = site.line_sum(cut);
    let end = Instant::now();

    // 独立逐项核对放在计时外，包含窗口复用、拓扑、燃料、等待原因和逐边功率。
    checks::decisions(stats, rebuild);
    site.verify(&rows, target, cut, rebuild);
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
    let start = Instant::now();
    let mut site = Site::new(options.sectors, options.limited);
    let setup = start.elapsed();
    pool.install(|| {
        let start = Instant::now();
        let stats = site.factory.plant.advance_parallel(1, &Pages, READ_PAGE).unwrap();
        let cold = start.elapsed();
        checks::decisions(stats, true);
        site.verify(&site.factory.plant.production_snapshot(1, 2), 1, None, false);
        println!(
            "case threads={threads} machines={} nodes={} sources={} chunks={} limited={} rebuild={} warmup={} steps={} \
             setup_ns={} cold_ns={}",
            site.factory.plant.next_machine_id(),
            site.factory.cables.len(),
            site.factory.plant.grid().spec().sources.len(),
            site.world.loaded_count(),
            options.limited,
            options.rebuild,
            options.warmup,
            options.steps,
            setup.as_nanos(),
            cold.as_nanos(),
        );
        for step in 0..options.warmup {
            measure(&mut site, step, options.rebuild);
        }
        let samples: Vec<_> = (0..options.steps)
            .map(|step| measure(&mut site, step, options.rebuild))
            .collect();
        for (step, s) in samples.iter().enumerate() {
            println!(
                "sample threads={threads} step={step} phase={} block={} edit_ns={} advance_ns={} \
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
fn block_changes_match_full_rebuild_in_both_supply_modes() {
    for limited in [false, true] {
        let mut options = Options {
            sectors: 4,
            threads: vec![1, 2],
            steps: 4,
            warmup: 0,
            limited,
            rebuild: false,
        };
        let local = run(&options, 2);
        options.rebuild = true;
        assert_eq!(local, run(&options, 1));
    }
}
