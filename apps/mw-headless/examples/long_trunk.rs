//! 实体长干线基准。计时范围为一次完整 World::advance，建局、命令、逐步验算与摘要另计。
//! cargo run --locked --release -p mw-headless --example long_trunk -- 40 1
//! 参数依次为步数、线程数，可再传机器数与发电机数，只跑一组。
//! 加 --switch 在 250 ms 拆除首段电缆、500 ms 接回，单列两次操作和重接线步耗时。
#![deny(missing_docs)]
#![forbid(unsafe_code)]

use mw_mod_machine::{AllocStrategy, MachineModule, MachineSnapshot, RecipeSpec, MACHINE_ID};
use mw_mod_power::{BlockPowerModule, PowerReading, BLOCK_POWER_ID};
use mw_runtime::{ModuleSet, RawCmd, World, WorldConfig};
use std::time::Instant;

const STEP_MS: u64 = 50;
const BATCH_MS: u64 = 1_000;
const POWER: u64 = 20;
const CASES: [(usize, usize); 4] = [(100, 5), (500, 25), (2_000, 100), (400, 400)];

struct Factory {
    world: World,
    op: u64,
}

impl Factory {
    fn submit(&mut self, target: &str, command: String) {
        self.op += 1;
        self.world
            .submit(RawCmd {
                target: target.into(),
                player: 1,
                op: self.op,
                expected_revision: self.world.revision(target).unwrap(),
                payload: command.as_bytes().to_vec(),
            })
            .unwrap_or_else(|e| panic!("{command}: {e:?}"));
    }

    fn setup(machines: usize, generators: usize, threads: usize) -> Self {
        assert!((1..=machines).contains(&generators));
        let recipe = RecipeSpec {
            id: 1,
            name: "base:stamp_copper_plate".into(),
            min_tier: 1,
            inputs: vec![(1, 2)],
            outputs: vec![(2, 1)],
            duration_ms: BATCH_MS,
            power: POWER,
        };
        let mut modules = ModuleSet::new();
        modules
            .add(BlockPowerModule)
            .add(MachineModule::new(AllocStrategy::Flow, vec![recipe]).wired());
        mw_headless::wire_circuit(&mut modules);
        let world = modules
            .build(WorldConfig {
                tick_ms: STEP_MS as u32,
                threads,
                seed: 42,
            })
            .unwrap();
        let mut f = Self { world, op: 0 };
        // 一条连续干线。两侧分别紧贴等距发电机和一格一台的机器。
        for x in 0..machines {
            f.submit(BLOCK_POWER_ID, format!("place {x} 0 1 base:cable"));
        }
        for i in 0..generators {
            let x = i * machines / generators;
            f.submit(BLOCK_POWER_ID, format!("place {x} 0 0 base:generator"));
            f.submit(BLOCK_POWER_ID, format!("fuel {x} 0 0 base:coal 64"));
        }
        for x in 0..machines {
            f.submit(MACHINE_ID, format!("place_machine {x} 0 2 1 1 64"));
            f.submit(MACHINE_ID, format!("insert {x} 0 2 1 64"));
            f.submit(MACHINE_ID, format!("order {x} 0 2 1 32"));
        }
        f
    }

    fn fuel(&self) -> u64 {
        self.world
            .snapshot::<PowerReading>()
            .unwrap()
            .1
            .energy
            .values()
            .sum()
    }
}

fn report(name: &str, values: &mut [u128]) {
    if values.is_empty() {
        return;
    }
    values.sort_unstable();
    let count = values.len();
    let percentile = |p: usize| values[(count * p).div_ceil(100) - 1];
    println!(
        "{name}_ns n={count} mean={} p50={} p95={} max={}",
        values.iter().sum::<u128>() / count as u128,
        percentile(50),
        percentile(95),
        percentile(100)
    );
}

fn run(machines: usize, generators: usize, threads: usize, steps: usize, switch: bool) -> u64 {
    let start = Instant::now();
    let mut f = Factory::setup(machines, generators, threads);
    let setup_ms = start.elapsed().as_millis();
    let initial = f.fuel();
    assert_eq!(initial, generators as u64 * 64 * 600_000);
    let mut previous = 0;
    let mut output = 0;
    let mut trace = 0_u64;
    let mut cold = 0;
    let mut all = Vec::with_capacity(steps);
    let mut steady = Vec::new();
    let mut boundary = Vec::new();
    let mut edit = Vec::new();
    let mut rewire = Vec::new();
    let mut powered = 0;
    let mut disconnected = None;
    for step in 1..=steps {
        let change = switch && matches!(step, 6 | 11);
        if change {
            let command = if step == 6 {
                "remove 0 0 1"
            } else {
                "place 0 0 1 base:cable"
            };
            let start = Instant::now();
            f.submit(BLOCK_POWER_ID, command.into());
            edit.push(start.elapsed().as_nanos());
        }
        let start = Instant::now();
        f.world.advance(STEP_MS).unwrap();
        let ns = start.elapsed().as_nanos();
        all.push(ns);

        let (_, state) = f.world.snapshot::<MachineSnapshot>().unwrap();
        assert_eq!(state.machines.len(), machines);
        assert_eq!(state.now_ms, step as u64 * STEP_MS);
        assert_eq!(state.total_energy, initial - f.fuel());
        let used = state.total_energy - previous;
        assert_eq!(used % (STEP_MS * POWER), 0);
        let count = used / (STEP_MS * POWER);
        if step == 1 {
            powered = count;
            assert!(powered > 0, "没有机器获得电力");
        }
        if switch && (6..=10).contains(&step) {
            assert!(count < powered, "拆线后供电未减少");
            disconnected = Some(count);
        } else {
            assert_eq!(count, powered, "稳定供电或复电后受电台数不符");
        }
        previous = state.total_energy;
        for machine in &state.machines {
            let work = machine.output_total * BATCH_MS + machine.progress_ms.unwrap_or_default();
            assert_eq!(machine.energy_used, POWER * work);
            let started = machine.output_total + machine.running_batches as u64;
            assert_eq!(machine.input_total + 2 * started, 64);
        }
        let next = state.machines.iter().map(|m| m.output_total).sum::<u64>();
        if step == 1 {
            cold = ns;
        } else if change {
            rewire.push(ns);
        } else if next != output {
            boundary.push(ns);
        } else {
            steady.push(ns);
        }
        output = next;
        trace = trace.rotate_left(7) ^ f.world.digest();
    }
    assert!(output > 0, "没有批次完工");
    println!(
        "machines={machines} generators={generators} threads={threads} steps={steps} \
         setup_ms={setup_ms} cold_ns={cold} powered={powered} output={output} \
         energy={previous} digest={:016x} trace={trace:016x}",
        f.world.digest()
    );
    report("all", &mut all);
    report("steady", &mut steady);
    report("boundary", &mut boundary);
    if let Some(count) = disconnected {
        println!("powered_disconnected={count}");
        report("edit", &mut edit);
        report("rewire", &mut rewire);
    }
    trace
}

fn main() {
    let mut args = Vec::new();
    let mut switch = false;
    for arg in std::env::args().skip(1) {
        if arg == "--switch" {
            switch = true;
        } else {
            args.push(arg.parse::<usize>().expect("需要整数或 --switch"));
        }
    }
    let steps = args.first().copied().unwrap_or(40);
    let threads = args.get(1).copied().unwrap_or(1);
    assert!(
        (20..=640).contains(&steps) && threads > 0,
        "需要 20 到 640 步和至少一个线程"
    );
    assert!(!switch || steps >= 25, "拆线场景至少需要 25 步");
    match args.as_slice() {
        [_, _, machines, generators] => {
            run(*machines, *generators, threads, steps, switch);
        }
        [] | [_] | [_, _] => {
            for (machines, generators) in CASES {
                run(machines, generators, threads, steps, switch);
            }
        }
        _ => panic!("参数应为步数、线程数，可再传机器数和发电机数"),
    }
}

#[test]
fn pause_and_resume_keep_the_same_trace_across_threads() {
    let switched = run(12, 2, 1, 40, true);
    assert_eq!(switched, run(12, 2, 2, 40, true));
    assert_ne!(switched, run(12, 2, 1, 40, false));
}
