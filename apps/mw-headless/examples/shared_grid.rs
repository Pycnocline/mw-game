//! 测量同一张星形电网上的逐事件推进与分页跳算。
//! cargo run --locked --release -p mw-headless --example shared_grid -- --help
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod grid_trace;
mod production_read;
use grid_trace::{baseline, sample, Scan, Timing};
use mw_machine::{Inventory, Machine, MachineView, Mode, Plant, Recipe};
use mw_power::{FlowAllocator, Grid, GridSpec, Link, LinkKind, Port, Source, SourceKind};
use rayon::{ThreadPool, ThreadPoolBuilder};

const THREADS: [usize; 4] = [1, 2, 4, 8];
const WARMUPS: usize = 2;
const CASES: [(&str, &str, u64); 4] = [
    ("full-cold", "full", 0),
    ("full-warm", "full", 1),
    ("limited-cold", "limited", 0),
    ("limited-warm", "limited", 1),
];
const FUEL: u64 = 150_000_000_000;
const POWER: u64 = 20;
const BRANCHES: usize = 100;
const PER_BRANCH: usize = 1_000;

/// 同时获电的台数由电源上限决定。每根支线都有足够余量。
struct Workload {
    machines: usize,
    powered: usize,
    target_ms: u64,
}

impl Workload {
    fn build(&self) -> Plant {
        let source = Source {
            port: Port {
                node: 0,
                tier: 7,
                width: 100,
                seq: 0,
            },
            priority: 0,
            max_output: self.powered as u64 * POWER,
            kind: SourceKind::Fuel,
        };
        let links = (1..=BRANCHES)
            .map(|b| Link {
                a: 0,
                b,
                capacity: 81_000,
                kind: LinkKind::Cable { rated_tier: 7 },
            })
            .collect();
        let mut grid = Grid::new(GridSpec {
            nodes: BRANCHES + 1,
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
                duration_ms: 1_000,
                power: POWER,
            }],
        };
        for id in 0..self.machines {
            let port = Port {
                node: 1 + id / PER_BRANCH,
                tier: 7,
                width: 1,
                seq: id as u32 + 1,
            };
            let mut machine = Machine::new(7, 1, port, Inventory::new(200), Inventory::new(200));
            machine.input.insert(1, 120);
            machine.set_order(recipe.clone(), 60, 0).unwrap();
            plant.add_machine(machine);
        }
        plant
    }

    /// 限供时前一组按编号连续工作 60 秒，订单完成当刻就轮到下一组扣料。
    fn verify(&self, plant: &Plant, reference: Option<&Plant>, checksum: Option<u64>) {
        assert_eq!(plant.now_ms(), self.target_ms);
        assert_eq!(plant.next_machine_id(), self.machines);
        if let Some(other) = reference {
            assert_eq!(plant.flows(), other.flows());
            assert_eq!(plant.grid().fuel(0), other.grid().fuel(0));
            assert_eq!(plant.now_ms(), other.now_ms());
        }
        let mut expected = 0;
        let mut used = 0;
        let mut links = vec![0; BRANCHES];
        for id in 0..self.machines {
            let m = plant.machine(id);
            if let Some(other) = reference {
                assert!(*m == *other.machine(id), "machine {id}");
            }
            let start = (id / self.powered) as u64 * 60_000;
            let elapsed = self.target_ms.saturating_sub(start).min(60_000);
            let running = self.target_ms >= start && elapsed < 60_000;
            let done = (elapsed / 1_000) as u32;
            let started = done + u32::from(running);
            let batches = m.batches();
            assert_eq!(batches.len(), usize::from(running), "machine {id}");
            assert_eq!(
                batches.first().map(|b| b.progress_ms),
                running.then_some(elapsed % 1_000),
                "machine {id}"
            );
            assert_eq!(m.input.count(1), 120 - 2 * started, "machine {id}");
            assert_eq!(m.output.count(2), done, "machine {id}");
            assert_eq!(m.output.reserved(2), u32::from(running), "machine {id}");
            assert_eq!(
                m.remaining_batches(),
                60 - u64::from(started),
                "machine {id}"
            );
            assert_eq!(m.energy_used(), POWER * elapsed, "machine {id}");
            if checksum.is_some() {
                expected = production_read::mix(
                    expected,
                    POWER * elapsed,
                    120 - 2 * started,
                    done,
                    60 - u64::from(started),
                );
            }
            used += POWER * elapsed;
            links[id / PER_BRANCH] += POWER * u64::from(running);
        }
        if let Some(actual) = checksum {
            assert_eq!(actual, expected, "ordered machine scan");
        }
        assert_eq!(plant.grid().fuel(0), FUEL - used);
        assert_eq!(plant.flows().source_out, [links.iter().sum::<u64>()]);
        assert_eq!(plant.flows().link_used, links);
    }
}

struct Options {
    machines: usize,
    target_ms: u64,
    page_size: usize,
    rounds: usize,
    baseline: bool,
    scan: Scan,
    only: Option<String>,
}

fn options() -> Options {
    let mut opts = Options {
        machines: 100_000,
        target_ms: 25_500,
        page_size: 512,
        rounds: 7,
        baseline: true,
        scan: Scan::Serial,
        only: None,
    };
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let mut value = || {
            args.next()
                .unwrap_or_else(|| panic!("missing value for {flag}"))
        };
        match flag.as_str() {
            "--machines" => opts.machines = value().parse().expect("invalid machine count"),
            "--to-ms" => opts.target_ms = value().parse().expect("invalid target time"),
            "--page-size" => opts.page_size = value().parse().expect("invalid page size"),
            "--rounds" => opts.rounds = value().parse().expect("invalid round count"),
            "--skip-baseline" => opts.baseline = false,
            "--skip-scan" => opts.scan.select(Scan::Skip),
            "--parallel-scan" => opts.scan.select(Scan::Parallel),
            "--state-scan" => opts.scan.select(Scan::State),
            "--native-scan" => opts.scan.select(Scan::Native),
            "--only" => {
                let case = value();
                assert!(
                    CASES.iter().any(|(name, _, _)| *name == case),
                    "unknown case {case}"
                );
                opts.only = Some(case);
            }
            "-h" | "--help" => {
                println!("shared_grid [--machines 100000] [--to-ms 25500] [--page-size 512] [--rounds 7] [--skip-baseline] [--skip-scan|--parallel-scan|--native-scan|--state-scan]");
                println!("--parallel-scan reads 512-machine slices on the current pool. The event baseline always reads serially.");
                println!("--state-scan exports each full machine save record, including allocation and release.");
                println!("--native-scan includes snapshot creation and scans the same 512-machine slices.");
                println!("advance_scan_speedup compares advance plus scan. speedup compares advance alone.");
                println!("--only full-cold|full-warm|limited-cold|limited-warm selects one case.");
                println!("--skip-scan skips the timed read pass, keeping all per-machine checks.");
                println!(
                    "4..=100000 machines, target 2..=60000 ms. Use at least 5 rounds for reports."
                );
                println!("--skip-baseline compares with the one-thread warmup and hand calculations only.");
                std::process::exit(0);
            }
            _ => panic!("unknown option {flag}"),
        }
    }
    assert!((4..=100_000).contains(&opts.machines));
    assert!((2..=60000).contains(&opts.target_ms) && opts.page_size > 0 && opts.rounds > 0);
    opts
}

fn run(opts: &Options, pools: &[ThreadPool; 4], supply: &str, powered: usize, start_ms: u64) {
    let case = Workload {
        machines: opts.machines,
        powered,
        target_ms: opts.target_ms,
    };
    println!(
        "case supply={supply} machines={} powered={powered} start_ms={start_ms} target_ms={} page_size={} rounds={} baseline={} warmup_rounds={WARMUPS} scan={}",
        case.machines, case.target_ms, opts.page_size, opts.rounds, opts.baseline, opts.scan.label()
    );
    let mut reference = opts.baseline.then(|| baseline(&case, start_ms, opts.scan));
    let mut samples: [Vec<Timing>; 4] = Default::default();
    for (phase, count) in [("warmup", WARMUPS), ("sample", opts.rounds)] {
        for round in 1..=count {
            for i in 0..THREADS.len() {
                let index = if round % 2 == 0 {
                    THREADS.len() - 1 - i
                } else {
                    i
                };
                let (plant, timing) = sample(
                    &case,
                    start_ms,
                    opts.page_size,
                    &pools[index],
                    round,
                    phase,
                    opts.scan,
                );
                case.verify(&plant, reference.as_ref(), timing.checksum);
                if reference.is_none() {
                    reference = Some(plant);
                }
                if phase == "sample" {
                    samples[index].push(timing);
                }
            }
        }
    }
    grid_trace::summarize(samples);
}

fn main() {
    let opts = options();
    // 各档复用自己的工作线程。主线程每次只向一个池提交任务，其余池空闲休眠。
    let pools = THREADS.map(|threads| {
        let pool = ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        let _ = pool.broadcast(|_| ());
        pool
    });
    for (name, supply, start_ms) in CASES {
        if opts.only.as_deref().is_some_and(|only| only != name) {
            continue;
        }
        let powered = if supply == "full" {
            opts.machines
        } else {
            opts.machines * 3 / 4
        };
        run(&opts, &pools, supply, powered, start_ms);
    }
}

#[test]
fn compare_actual_pools_on_partial_pages() {
    for powered in [1031, 773] {
        let case = Workload {
            machines: 1031,
            powered,
            target_ms: 3501,
        };
        let reference = baseline(&case, 0, Scan::Serial);
        for n in THREADS {
            let pool = ThreadPoolBuilder::new().num_threads(n).build().unwrap();
            for start in [0, 1] {
                for scan in [Scan::Serial, Scan::Parallel, Scan::Native, Scan::State] {
                    let (plant, timing) = sample(&case, start, 128, &pool, 1, "check", scan);
                    case.verify(&plant, Some(&reference), timing.checksum);
                }
            }
        }
    }
}
