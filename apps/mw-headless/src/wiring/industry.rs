//! 只量独立产线的结算。每线有独立世界和设备，不含地形、读档、收发和建网开销。
use super::{machine, pair, ModuleSet, RawCmd, World, WorldConfig};
use mw_bench::{stats, Clock, SystemClock};
use mw_mod_machine::{MachineSnapshot, MACHINE_ID};
use mw_mod_power::{BlockPowerModule, PowerReading, BLOCK_POWER_ID};
use std::sync::Barrier;

const LINES: usize = 32;
const BATCHES: u64 = 50;
const STEP_MS: u64 = 50;

fn line() -> Result<World, String> {
    let mut set = ModuleSet::new();
    set.add(BlockPowerModule).add(machine().wired());
    pair(&mut set);
    let mut world = set
        .build(WorldConfig {
            threads: 1,
            tick_ms: STEP_MS as u32,
            ..Default::default()
        })
        .map_err(|e| format!("产线装配 {e:?}"))?;
    for (i, (target, cmd)) in [
        (BLOCK_POWER_ID, "place 0 0 0 base:generator"),
        (BLOCK_POWER_ID, "place 1 0 0 base:cable"),
        (BLOCK_POWER_ID, "fuel 0 0 0 base:coal 2"),
        (MACHINE_ID, "place_machine 2 0 0 1 1 256"),
        (MACHINE_ID, "insert 2 0 0 1 100"),
        (MACHINE_ID, "order 2 0 0 1 50"),
    ]
    .into_iter()
    .enumerate()
    {
        let c = RawCmd {
            target: target.into(),
            op: i as u64 + 1,
            player: 1,
            expected_revision: world.revision(target).ok_or(target)?,
            payload: cmd.as_bytes().to_vec(),
        };
        world.submit(c).map_err(|e| format!("产线配置 {e:?}"))?;
    }
    Ok(world)
}

fn checked_digest(lines: &[World]) -> Result<Vec<u64>, String> {
    let mut result = Vec::new();
    for world in lines {
        let machine = &world
            .snapshot::<MachineSnapshot>()
            .ok_or("机器快照缺失")?
            .1
            .machines[0];
        let fuel = world
            .snapshot::<PowerReading>()
            .ok_or("电网快照缺失")?
            .1
            .energy
            .values()
            .sum::<u64>();
        if (
            machine.input_total,
            machine.output_total,
            machine.energy_used,
            fuel,
        ) != (0, BATCHES, 1_000_000, 200_000)
        {
            return Err(format!("工业基准未守恒 {machine:?} 剩余燃料 {fuel}"));
        }
        result.push(world.digest());
    }
    Ok(result)
}

pub(crate) fn run() -> Result<(), String> {
    let mut reference = None;
    let mut base = 0;
    for n in [1, 2, 4, 8] {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(n)
            .build()
            .map_err(|e| e.to_string())?;
        // 各工作线程独立装配自己的世界，所有产线就绪后统一起跑。
        let barrier = Barrier::new(n);
        let runs = pool
            .broadcast(|_| {
                let lines = (0..LINES / n)
                    .map(|_| line())
                    .collect::<Result<Vec<_>, _>>();
                barrier.wait();
                let mut lines = lines?;
                let mut clock = SystemClock::new();
                let mut times = Vec::new();
                for _ in 0..BATCHES * 1000 / STEP_MS {
                    let start = clock.now_ns();
                    for w in &mut lines {
                        w.step().map_err(|e| format!("产线推进 {e:?}"))?;
                    }
                    times.push(clock.now_ns() - start);
                }
                let sample = stats(&times, Some(1000 / STEP_MS), BATCHES * 1000)
                    .map_err(|e| format!("负载统计 {e:?}"))?;
                Ok::<_, String>((sample, checked_digest(&lines)?))
            })
            .into_iter()
            .collect::<Result<Vec<_>, _>>()?;
        let sample = &runs.iter().max_by_key(|r| r.0.total_ns).unwrap().0;
        let digest = runs.iter().flat_map(|r| &r.1).fold(0u64, |hash, value| {
            (hash ^ value).wrapping_mul(0x100_0000_01b3)
        });
        if *reference.get_or_insert(digest) != digest {
            return Err("工业基准跨线程摘要不同".into());
        }
        if n == 1 {
            base = sample.total_ns;
        }
        let speed = base * 1000 / sample.total_ns.max(1);
        println!("industry lines={LINES} batches={} threads={n} total_ns={} p99_ns={} speedup={}.{:03} digest={digest:016x}",LINES as u64*BATCHES,sample.total_ns,sample.p99_ns,speed/1000,speed%1000);
    }
    Ok(())
}
