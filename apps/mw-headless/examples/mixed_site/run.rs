//! 推进场景并分项计时。分项取自生产推进自带的阶段通知，不另写一套推进顺序。
use super::site::Site;
use mw_bench::stats;
use mw_machine::MachineView;
use mw_runtime::SimPool;
use mw_save::{SaveError, StateStore};
use std::collections::BTreeMap;
use std::time::Instant;

/// 分项名称。`events` 是宿主每刻喂事件与重建检查，其余来自工业推进的阶段通知。
pub const PHASES: [&str; 7] = [
    "events",
    "orders",
    "solve",
    "event_limits",
    "logistics",
    "advance",
    "total",
];
/// 每步游戏时间。
const STEP_MS: u64 = 50;

/// 一组样本的中位数、P99 与最大值（纳秒）。
pub struct Dist {
    pub median_ns: u64,
    pub p99_ns: u64,
    pub max_ns: u64,
}

fn dist(v: &[u64]) -> Result<Dist, String> {
    let s = stats(v, None, 0).map_err(|e| format!("{e:?}"))?;
    Ok(Dist {
        median_ns: s.median_ns,
        p99_ns: s.p99_ns,
        max_ns: v.iter().copied().max().unwrap_or(0),
    })
}

/// 内存存储：按域名排序收下，便于核对字节。
#[derive(Default)]
struct Mem(BTreeMap<String, Vec<u8>>);

impl StateStore for Mem {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(self.0.get(domain).cloned())
    }
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.0.insert(domain.into(), bytes.to_vec());
        Ok(())
    }
}

/// 一次运行（一个规模、一个线程数）的结果。
pub struct Run {
    pub threads: usize,
    pub phases: Vec<Dist>,
    pub allocs_per_step: f64,
    pub bytes_per_step: f64,
    /// 测量窗口内存活字节的净变化。
    pub live_bytes: i64,
    pub save: Dist,
    pub save_bytes: u64,
    /// 推进结束时全部存档域的摘要，各线程数必须一致。
    pub digest: u64,
    /// 结束时做过活的机器数。
    pub worked: usize,
    /// 结束时管内在途件数。
    pub in_transit: u32,
    /// 结束时成品箱里的件数。
    pub delivered: u64,
}

fn fnv(domains: &BTreeMap<String, Vec<u8>>) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for (name, bytes) in domains {
        for &b in name.as_bytes().iter().chain([0].iter()).chain(bytes) {
            h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
        }
    }
    h
}

/// 一步：喂事件，再按游戏时间推进，各分项累加到 `ns`。
pub fn step(site: &mut Site, pool: Option<&SimPool>, ns: &mut [u64; 7]) -> Result<(), String> {
    let start = Instant::now();
    let events = site.world.drain_events();
    let mut lost = site.chests.on_events(&site.world, &events);
    lost.extend(site.state.on_events(&site.world, &events, &mut site.chests));
    if !lost.is_empty() {
        return Err(format!("推进中掉落了 {} 项", lost.len()));
    }
    for (pos, block) in site.state.take_block_edits(&site.world) {
        site.world.set_block(pos, block);
    }
    let mut last = Instant::now();
    ns[0] += (last - start).as_nanos() as u64;
    if site.game {
        site.state.advance(STEP_MS)?;
        ns[6] += start.elapsed().as_nanos() as u64;
        return Ok(());
    }
    site.state
        .industry
        .shop
        .advance_scheduled(STEP_MS, pool, |name| {
            let now = Instant::now();
            let i = match name {
                "industry.orders" => 1,
                "industry.solve" => 2,
                "industry.event_limits" => 3,
                "industry.clients" => 4,
                "industry.advance" => 5,
                _ => return,
            };
            ns[i] += (now - last).as_nanos() as u64;
            last = now;
        })?;
    ns[6] += start.elapsed().as_nanos() as u64;
    Ok(())
}

/// 全部存档域的摘要。
pub fn digest(site: &mut Site) -> Result<u64, String> {
    let mut store = Mem::default();
    let failed = site.state.save_domains(&mut store);
    if failed.is_empty() {
        Ok(fnv(&store.0))
    } else {
        Err(format!("存档失败 {failed:?}"))
    }
}

/// 跑 `warmup` 步预热和 `steps` 步测量，再存档 `saves` 次。
pub fn run(
    n: usize,
    storage: bool,
    threads: usize,
    warmup: usize,
    steps: usize,
    saves: usize,
    (game, short): (bool, bool),
) -> Result<(Site, Run), String> {
    let mut site = Site::build_powered(n, storage, short)?;
    site.game = game;
    let items = site.state.industry.items().len() as u32;
    let pool = (threads > 1).then(|| SimPool::new(threads)).transpose()?;
    for _ in 0..warmup {
        step(&mut site, pool.as_ref(), &mut [0; 7])?;
    }
    let mut samples: [Vec<u64>; 7] = Default::default();
    crate::scale_curve::alloc::start();
    let before = crate::scale_curve::alloc::read();
    for _ in 0..steps {
        let mut ns = [0; 7];
        step(&mut site, pool.as_ref(), &mut ns)?;
        for (all, one) in samples.iter_mut().zip(ns) {
            all.push(one);
        }
    }
    let after = crate::scale_curve::alloc::stop();
    let mut store = Mem::default();
    let mut save = Vec::new();
    for _ in 0..saves {
        let start = Instant::now();
        let failed = site.state.save_domains(&mut store);
        save.push(start.elapsed().as_nanos() as u64);
        if !failed.is_empty() {
            return Err(format!("存档失败 {failed:?}"));
        }
    }
    let worked = site
        .machines
        .iter()
        .filter(|&&p| {
            site.state
                .industry
                .read_machine(p, |m| m.energy_used() > 0)
                .unwrap_or(false)
        })
        .count();
    let mut delivered = 0;
    for &p in &site.outputs {
        let chest = site
            .chests
            .chest_at(&site.world, p)
            .ok_or("成品箱没有登记")?;
        let chest = chest.read().map_err(|_| "成品箱被占用")?;
        delivered += (0..items)
            .map(|i| u64::from(chest.count_of(i)))
            .sum::<u64>();
    }
    let digest = digest(&mut site)?;
    let run = Run {
        threads,
        phases: samples.iter().map(|v| dist(v)).collect::<Result<_, _>>()?,
        allocs_per_step: (after.allocs - before.allocs) as f64 / steps as f64,
        bytes_per_step: (after.bytes - before.bytes) as f64 / steps as f64,
        live_bytes: after.live - before.live,
        save: dist(&save)?,
        save_bytes: store.0.values().map(|v| v.len() as u64).sum(),
        digest,
        worked,
        in_transit: site.state.industry.pipes().in_transit(),
        delivered,
    };
    Ok((site, run))
}
