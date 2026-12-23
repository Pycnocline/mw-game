//! 热点聚合表：系统、区域、站点三级累计，以及线程本地的批量缓冲。

use mw_coord::Coord;
use std::collections::{BTreeMap, HashMap};

/// 一个统计项的累计值。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stat {
    /// 计时次数。
    pub calls: u64,
    /// 累计耗时，纳秒。
    pub total_ns: u64,
    /// 单次最大耗时，纳秒。
    pub max_ns: u64,
    /// 工作量计数（系统自报，例如到期站点数）。
    pub work: u64,
}

impl Stat {
    pub(crate) fn add(&mut self, ns: u64, work: u64) {
        self.calls += 1;
        self.total_ns += ns;
        self.max_ns = self.max_ns.max(ns);
        self.work += work;
    }
}

/// 区域坐标与划分位移：边长为 `1 << (shift + 4)` 个方块。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RegionKey {
    /// 区域横坐标。
    pub x: Coord,
    /// 区域纵深坐标。
    pub z: Coord,
    /// 区域边长以区块计的 2 的幂次。
    pub shift: u8,
}

/// 单个站点（机器）的位置。
pub type SitePos = (Coord, Coord, Coord);

/// 一条站点计时记录，由宿主在线程内先攒起来再一次性提交。
struct Rec {
    system: &'static str,
    region: RegionKey,
    pos: SitePos,
    ns: u64,
}

/// 线程本地的批量缓冲。每个区域任务一个，结束时交给 [`crate::hotspot::Hotspots::flush`]。
#[derive(Default)]
pub struct Batch {
    recs: Vec<Rec>,
}

impl Batch {
    /// 记一次站点结算耗时。
    pub fn site(&mut self, system: &'static str, region: RegionKey, pos: SitePos, ns: u64) {
        self.recs.push(Rec {
            system,
            region,
            pos,
            ns,
        });
    }
}

pub(super) type SiteRow = (RegionKey, Stat);

#[derive(Default)]
pub(super) struct Table {
    pub systems: BTreeMap<&'static str, Stat>,
    pub regions: HashMap<(&'static str, RegionKey), Stat>,
    pub sites: HashMap<(&'static str, SitePos), SiteRow>,
    pub ticks: u64,
    pub sampled_ticks: u64,
}

impl Table {
    pub fn absorb(&mut self, batch: Batch, cap: usize) {
        for r in batch.recs {
            self.regions
                .entry((r.system, r.region))
                .or_default()
                .add(r.ns, 1);
            self.sites
                .entry((r.system, r.pos))
                .or_insert((r.region, Stat::default()))
                .1
                .add(r.ns, 1);
        }
        if self.sites.len() > cap.saturating_mul(2) {
            self.prune(cap);
        }
    }

    /// 只保留累计耗时最高的 `cap` 个站点，防止内存随机器数增长。
    fn prune(&mut self, cap: usize) {
        let mut rows: Vec<_> = self.sites.iter().map(|(k, v)| (v.1.total_ns, *k)).collect();
        rows.sort_unstable_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        for (_, k) in rows.into_iter().skip(cap) {
            self.sites.remove(&k);
        }
    }
}
