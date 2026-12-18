//! M3 无窗口负载。相同游戏时刻同步拆线或重连并生成新区块，
//! 统计每步耗时与积压，不计建池、初始建网、验算、打印和图形开销。
mod grid;
use grid::{Bus, DEVICES, GROUPS};
use mw_bench::{stats, Clock, Stats, SystemClock};
use mw_world::{ChunkPos, Registry};
use mw_worldgen::{access::digest, Palette, WorldGen};
use rayon::prelude::*;
use rayon::ThreadPoolBuilder;

const SEED: i64 = 792;
const WINDOW_MS: u64 = 250;
const WINDOWS: u64 = 20;
const CHUNKS: u64 = 16;

// 两个分支的墙钟耗时可重叠，不能相加求总耗时。只在拆接线的更新步测量。
#[derive(Default)]
struct BranchTimes {
    rewire_ns: u64,
    terrain_ns: u64,
}
fn timed<T>(f: impl FnOnce() -> T) -> (T, u64) {
    let mut clock = SystemClock::new();
    let v = f();
    (v, clock.now_ns())
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Checkpoint {
    used: u64,
    devices: Vec<u64>,
    terrain: Vec<u64>,
}
impl Checkpoint {
    fn digest(&self, previous: u64) -> u64 {
        self.devices
            .iter()
            .chain(&self.terrain)
            .fold(previous ^ self.used, |h, v| {
                (h ^ v).wrapping_mul(0x100_0000_01b3)
            })
    }
}

fn generate(world: &WorldGen, round: u64) -> Vec<u64> {
    (0..CHUNKS)
        .into_par_iter()
        .map(|offset| {
            let n = (round * CHUNKS + offset) as i32;
            let p = ChunkPos::new(n / 8 - 5, 1 + n % 4, n % 8 - 4);
            digest(&world.chunk(p))
        })
        .collect()
}

fn simulate(
    world: &WorldGen,
    nets: usize,
    tps: u64,
    windows: u64,
) -> Result<(Vec<Checkpoint>, Stats, BranchTimes), String> {
    let mut buses: Vec<_> = (0..nets).map(|_| Bus::build(GROUPS / nets)).collect();
    let steps = WINDOW_MS * tps / 1000;
    let mut clock = SystemClock::new();
    let mut times = Vec::with_capacity((steps * windows) as usize);
    let mut checkpoints = Vec::new();
    let mut branches = BranchTimes::default();
    for round in 0..windows {
        let mut terrain = Vec::new();
        for i in 0..steps {
            // 取相邻绝对时间戳之差，60/120 次更新时每秒仍恰好推进 1000 毫秒。
            let dt = (i + 1) * 1000 / tps - i * 1000 / tps;
            let start = clock.now_ns();
            let mut advance = || {
                buses
                    .par_iter_mut()
                    .for_each(|b| b.advance((i == 0).then_some(round), dt))
            };
            if i == 0 {
                // 区块与电网竞争同一个固定大小的工作池，不创建额外生成线程。
                let (((), grid_ns), (chunks, terrain_ns)) =
                    rayon::join(|| timed(advance), || timed(|| generate(world, round)));
                terrain = chunks;
                branches.rewire_ns += grid_ns;
                branches.terrain_ns += terrain_ns;
            } else {
                advance();
            }
            times.push(clock.now_ns() - start);
        }
        for bus in &buses {
            bus.verify(round)?;
        }
        checkpoints.push(Checkpoint {
            used: buses.iter().map(Bus::used).sum(),
            devices: buses.iter().flat_map(Bus::readings).collect(),
            terrain,
        });
    }
    let s =
        stats(&times, Some(tps), windows * WINDOW_MS).map_err(|e| format!("负载统计错误 {e:?}"))?;
    Ok((checkpoints, s, branches))
}

fn run_case(
    world: &WorldGen,
    nets: usize,
    tps: u64,
    threads: usize,
    windows: u64,
) -> Result<(Vec<Checkpoint>, Stats, BranchTimes), String> {
    let pool = ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .map_err(|e| e.to_string())?;
    pool.install(|| simulate(world, nets, tps, windows))
}

fn peak_kib() -> String {
    // 进程启动至全部场景结束的高水位；不同场景间不重置，不能视为单场景峰值。
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines().find_map(|line| {
                line.strip_prefix("VmHWM:")?
                    .split_whitespace()
                    .next()
                    .map(str::to_owned)
            })
        })
        .unwrap_or_else(|| "unavailable".into())
}

/// 以单网、20 次更新、单线程为状态对照，以同拓扑同频率单线程耗时为加速比基线。
pub(crate) fn run() -> Result<(), String> {
    let world = WorldGen::standard(SEED, Palette::register(&mut Registry::new())?);
    let mut reference = None;
    println!("m3 seed={SEED} sources={GROUPS} loads={DEVICES} duration_ms={} interval_ms={WINDOW_MS} chunks={}",WINDOW_MS*WINDOWS,WINDOWS*CHUNKS);
    for nets in [1, GROUPS] {
        for tps in [20, 60, 120] {
            let mut base = 0;
            for threads in [1, 2, 4, 8] {
                let (checkpoints, s, branches) = run_case(&world, nets, tps, threads, WINDOWS)?;
                let label = format!("m3 nets={nets} tps={tps} threads={threads}");
                let expected = reference.get_or_insert_with(|| checkpoints.clone());
                for (i, c) in checkpoints.iter().enumerate() {
                    if *c != expected[i] {
                        return Err(format!(
                            "{label} 在 {} 毫秒时设备供电或地形不一致",
                            (i as u64 + 1) * WINDOW_MS
                        ));
                    }
                }
                let hash = checkpoints
                    .iter()
                    .fold(0xcbf2_9ce4_8422_2325, |h, c| c.digest(h));
                println!(
                    "{label} digest={hash:016x} energy_mu={}",
                    checkpoints.last().unwrap().used
                );
                if threads == 1 {
                    base = s.total_ns;
                }
                let speed = 1000 * u128::from(base) / u128::from(s.total_ns.max(1));
                eprintln!(
                     "{label} steps={} total_ns={} p99_ns={} peak_backlog_ns={} end_backlog_ns={} rewire_ns={} terrain_ns={} speedup={}.{:03}",
                     s.n,s.total_ns,s.p99_ns,s.peak_backlog_ns,s.end_backlog_ns,branches.rewire_ns,branches.terrain_ns,speed/1000,speed%1000
                 );
            }
        }
    }
    eprintln!("m3 process_peak_rss_kib={}", peak_kib());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn common_clock_and_real_disconnect() {
        let world = WorldGen::standard(SEED, Palette::register(&mut Registry::new()).unwrap());
        let (single, s, _) = run_case(&world, 1, 20, 1, 2).unwrap();
        let (many, m, _) = run_case(&world, GROUPS, 120, 2, 2).unwrap();
        assert_eq!(s.n, 10);
        assert_eq!(m.n, 60);
        assert_eq!(single, many);
        assert_eq!(
            single[0].devices.iter().filter(|&&v| v == 0).count(),
            DEVICES / 4
        );
        assert_eq!(single[0].used, 960_000);
        assert_eq!(single[1].used, 2_240_000);
        assert_eq!(single[1].terrain.len(), CHUNKS as usize);
        assert_ne!(single[0].terrain, single[1].terrain);
    }
}
