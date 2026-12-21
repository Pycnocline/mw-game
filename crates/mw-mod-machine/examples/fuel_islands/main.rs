//! 万台同节点独立供电。每对发电机和机器共用一个电缆节点，各节点间没有导线。
//! cargo run --release --locked -p mw-mod-machine --example fuel_islands -- \
//!     --threads 1,2,4,8 --hz 60 --supply fuel --stages
//! 预热 1 秒，计时 10 秒。补燃料、核账不计入推进。命中数包含预热阶段。
//! --dry 让第一台发电机始终缺油，测量其余机器正常工作时的回退成本。
//! --full 每帧另写出全表，--mixed 交替使用两种功率，检验授权顺序。首帧另列。
use mw_machine::{register_machine_blocks, Inventory, Machine, Mode, Recipe};
use mw_mod_machine::Workshop;
use mw_power::{Grid, GridSpec, Port, Source, SourceKind};
use mw_runtime::SimPool;
use mw_world::Registry;
use std::time::Instant;

const COUNT: usize = 10_000;
const STOCK: u32 = 256;
const TANK: u64 = 38_400;
const PERIODS: [u64; 5] = [180, 240, 360, 460, 580];

fn watts(i: usize, mixed: bool) -> u64 {
    10 + u64::from(mixed && i % 2 == 1)
}

fn port(node: usize, seq: u32) -> Port {
    Port {
        node,
        tier: 1,
        width: 1,
        seq,
    }
}

#[derive(Clone, Copy)]
struct Case {
    kind: SourceKind,
    mixed: bool,
    dry: bool,
}

fn build(Case { kind, mixed, dry }: Case) -> Workshop {
    let mut blocks = Registry::new();
    register_machine_blocks(&mut blocks).unwrap();
    let mut shop = Workshop::new(&blocks).unwrap();
    let plant = &mut shop.factory.plant;
    let sources = (0..COUNT)
        .map(|i| Source {
            port: port(i, i as u32),
            kind,
            priority: 3,
            max_output: 30,
        })
        .collect();
    let mut grid = Grid::new(GridSpec {
        nodes: COUNT,
        sources,
        ..Default::default()
    });
    for i in 0..COUNT {
        match kind {
            SourceKind::Fuel => grid.add_fuel(i, if dry && i == 0 { 0 } else { TANK }),
            SourceKind::Free => grid.set_free_output(i, 30),
        }
    }
    *plant.grid_mut() = grid;
    for i in 0..COUNT {
        let mut machine = Machine::new(
            1,
            1,
            // 设备和发电机各自按放置顺序编号，故意让两侧序号相同。
            port(i, i as u32),
            Inventory::new(1024),
            Inventory::new(1024),
        );
        machine.input.insert(1, STOCK);
        let mode = i % PERIODS.len();
        let recipe = Recipe {
            id: 1 + mode as u32,
            inputs: vec![(1, 1)],
            outputs: vec![(2, 1)],
            min_tier: 0,
            fluids: Default::default(),
            modes: vec![Mode {
                duration_ms: PERIODS[mode],
                power: watts(i, mixed),
            }],
        };
        machine.set_order(recipe, STOCK.into(), 0).unwrap();
        plant.add_machine(machine);
    }
    shop
}

fn mix(hash: &mut u64, value: u64) {
    *hash = (*hash ^ value).wrapping_mul(0x100000001b3);
}

// 沿用区域工场的逐秒摘要。燃料另按每台实际消耗核对，便于比较两种供给。
fn audit(shop: &Workshop, pool: Option<&SimPool>, case: Case, hash: &mut u64) {
    let Case { kind, mixed, dry } = case;
    let plant = &shop.factory.plant;
    let now = plant.now_ms();
    let flows = plant.flows();
    assert_eq!(flows.source_out.len(), COUNT);
    assert_eq!(flows.loads.len(), COUNT);
    // 在制设备先申请，恰在本时刻完成并重新开工的设备排在后面。
    let draw = |i| if dry && i == 0 { 0 } else { watts(i, mixed) };
    let starting = |i: &usize| (dry && *i == 0) || now % PERIODS[i % PERIODS.len()] == 0;
    let order = (0..COUNT)
        .filter(|i| !starting(i))
        .chain((0..COUNT).filter(starting));
    for (i, (load, machine)) in flows.loads.iter().zip(order).enumerate() {
        assert_eq!(load.id, i);
        assert_eq!(load.granted, draw(machine));
    }
    for (i, &power) in flows.source_out.iter().enumerate() {
        assert_eq!(power, draw(i));
        mix(hash, power);
    }
    let mut rows = Vec::new();
    shop.read_production_into(1, 2, pool, &mut rows);
    assert_eq!(rows.len(), COUNT);
    for (i, row) in rows.iter().enumerate() {
        let period = PERIODS[i % PERIODS.len()];
        let done = now / period;
        assert_eq!(row.id, i);
        if dry && i == 0 {
            assert_eq!(plant.grid().fuel(i), 0);
            assert_eq!(
                (row.energy_used, row.next_seq, row.remaining_batches),
                (0, 0, STOCK.into())
            );
            assert_eq!((row.input, row.output), (STOCK, 0));
            continue;
        }
        let draw = watts(i, mixed);
        assert_eq!(row.energy_used, now * draw);
        if kind == SourceKind::Fuel {
            // 3、6、9 秒的核账均在补给前。
            let supplied = TANK + ((now - 1) / 3_000) * 3_000 * draw;
            assert_eq!(plant.grid().fuel(i) + row.energy_used, supplied);
        }
        assert_eq!(row.next_seq, done + 1);
        assert_eq!(row.remaining_batches, u64::from(STOCK) - done - 1);
        assert_eq!(u64::from(row.input), row.remaining_batches);
        assert_eq!(u64::from(row.output), done);
        for value in [
            row.energy_used,
            row.next_seq,
            row.remaining_batches,
            u64::from(row.input),
            u64::from(row.output),
        ] {
            mix(hash, value);
        }
        if now == 11_000 {
            let m = plant.machine(i);
            assert_eq!(m.input.count(1), row.input);
            assert_eq!(m.output.count(2), row.output);
            let state = m.capture();
            assert_eq!(state.energy_used, row.energy_used);
            assert_eq!(state.next_seq, row.next_seq);
            assert_eq!(state.batches.len(), 1);
            assert_eq!(state.batches[0].progress_ms, now % period);
        }
    }
    mix(hash, now);
}

fn run(case: Case, threads: usize, hz: u64, stages: bool, full: bool) -> u64 {
    let Case { kind, mixed, dry } = case;
    let pool = (threads > 1).then(|| SimPool::new(threads).unwrap());
    let pool = pool.as_ref();
    let mut shop = build(case);
    let fuel = kind == SourceKind::Fuel;
    let mut rows = Vec::new();
    let mut cold = 0;
    let mut hash = 0xcbf29ce484222325;
    let mut hits = 0;
    let frames = 10 * hz;
    let mut times = Vec::with_capacity(frames as usize);
    let mut totals = [0u64; 4];
    for frame in 0..hz + frames {
        if fuel && frame > 0 && frame % (3 * hz) == 0 {
            let grid = shop.factory.plant.grid_mut();
            for i in usize::from(dry)..COUNT {
                let refill = watts(i, mixed) * 3_000;
                assert_eq!(grid.fuel(i), TANK - refill);
                grid.add_fuel(i, refill);
            }
        }
        let target = (frame + 1) * 1000 / hz;
        let dt = target - shop.now_ms();
        let start = Instant::now();
        if stages {
            let mut last = start;
            shop.advance_scheduled(dt, pool, |phase| {
                let t = Instant::now();
                let elapsed = (t - last).as_nanos() as u64;
                last = t;
                let i = match phase {
                    "industry.orders" => 0,
                    "industry.solve" => 1,
                    "industry.event_limits" => 2,
                    "industry.advance" => 3,
                    _ => return,
                };
                if frame >= hz {
                    totals[i] += elapsed;
                }
            })
            .unwrap();
        } else {
            shop.advance_scheduled(dt, pool, |_| {}).unwrap();
        }
        if full {
            shop.read_production_into(1, 2, pool, &mut rows);
            std::hint::black_box(&rows);
        }
        let elapsed = start.elapsed().as_nanos() as u64;
        if frame == 0 {
            cold = elapsed;
        } else if frame >= hz {
            times.push(elapsed);
        }
        hits += usize::from(shop.factory.plant.district_stats().is_some());
        if (frame + 1) % hz == 0 {
            assert_eq!(shop.now_ms(), target);
            audit(&shop, pool, case, &mut hash);
        }
    }
    times.sort_unstable();
    let avg = times.iter().sum::<u64>() as f64 / frames as f64;
    let p99 = times[(times.len() * 99).div_ceil(100) - 1];
    let max = times.last().unwrap();
    let supply = if dry {
        "dry"
    } else if fuel {
        "fuel"
    } else {
        "free"
    };
    print!("{supply},{threads},{hz},{hz},{frames},{hits},{avg:.2},{p99},{max},{hash:016x},{cold},{full},{mixed}");
    for total in totals {
        if stages {
            print!(",{:.2}", total as f64 / frames as f64);
        } else {
            print!(",");
        }
    }
    println!();
    hash
}

fn main() {
    let mut threads = vec![1, 2, 4, 8];
    let mut hz = 60;
    let mut kind = SourceKind::Fuel;
    let mut stages = false;
    let mut full = false;
    let mut mixed = false;
    let mut dry = false;
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--threads" => {
                threads = args
                    .next()
                    .expect("缺少线程数")
                    .split(',')
                    .map(|n| n.parse::<usize>().expect("请用逗号分隔线程数"))
                    .collect();
                assert!(threads.iter().all(|&n| n > 0));
            }
            "--hz" => {
                hz = args.next().expect("缺少更新频率").parse().unwrap();
                assert!(matches!(hz, 20 | 60 | 120));
            }
            "--supply" => {
                kind = match args.next().as_deref() {
                    Some("free") => SourceKind::Free,
                    Some("fuel") => SourceKind::Fuel,
                    _ => panic!("--supply 只接受 fuel 或 free"),
                };
            }
            "--stages" => stages = true,
            "--full" => full = true,
            "--mixed" => mixed = true,
            "--dry" => dry = true,
            _ => panic!("未知选项 {flag}"),
        }
    }
    assert!(!dry || kind == SourceKind::Fuel, "--dry 只适用于燃料电源");
    println!("supply,threads,hz,warmup,frames,hits,avg_ns,p99_ns,max_ns,hash,cold_ns,full,mixed,orders_ns,solve_ns,event_limits_ns,advance_ns");
    let case = Case { kind, mixed, dry };
    let mut reference = None;
    for n in threads {
        let hash = run(case, n, hz, stages, full);
        assert_eq!(hash, *reference.get_or_insert(hash));
    }
}
