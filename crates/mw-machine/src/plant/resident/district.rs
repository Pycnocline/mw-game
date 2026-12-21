//! 电气分区跟着导线和电源走，工作页跟着机器编号走。两者都不依赖线程数。
use super::{forest::Forest, visit, Page, PageExecutor, Plant, Resident};
use mw_power::{RegionalGrid, RegionalLoop, SourceKind};

/// 连续生产窗口最近一次推进的诊断。普通事件路径不报告区域复用。
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct DistrictStats {
    /// 单源分区树的末级分区数，或满供森林和环网实际出力的电源数。
    pub regions: usize,
    /// 本步各次分配触及的区域数之和，可能重复。
    pub touched: usize,
    /// 本步是否在改线后保留了负载授权。
    pub rewired: bool,
}

enum Network {
    Tree(Box<RegionalGrid>),
    Loop(Box<RegionalLoop>),
    Forest(Box<Forest>),
}

pub(super) struct Dispatch {
    network: Network,
    stats: DistrictStats,
}

impl Dispatch {
    pub(super) fn build(p: &Plant) -> Option<Self> {
        let spec = p.grid.spec();
        let sources = spec.sources.len();
        let edges = spec.links.len();
        if !spec.stores.is_empty() || sources == 0 {
            return None;
        }
        let fuel = spec.sources.iter().any(|s| s.kind == SourceKind::Fuel);
        // 无导线且电源数等于机器数时，满供窗口要求每个电源独自带一台。
        // 有空油箱就不必在每次重试时收集所有工作页并做一次注定失败的分配。
        if edges == 0
            && sources == p.next_id
            && fuel
            && spec
                .sources
                .iter()
                .enumerate()
                .any(|(i, s)| s.kind == SourceKind::Fuel && p.grid.fuel(i) == 0)
        {
            return None;
        }
        let network = if !fuel && edges > 0 && sources == 1 && edges + 1 == spec.nodes {
            Network::Tree(Box::default())
        } else if edges.saturating_add(sources) <= spec.nodes {
            // 每棵树至多有一个电源，包括发电机和设备同接一个电缆节点的情形。
            // 这里只做规模筛选，满供和接线仍由 Forest 逐项核实。
            Network::Forest(Box::new(Forest::new(fuel)))
        } else if !fuel
            && edges > 0
            && p.allocator.supports_mesh_windows()
            && (sources == 1 || p.allocator.supports_multi_source_windows())
            && (edges == spec.nodes || edges + 1 == spec.nodes)
        {
            Network::Loop(Box::default())
        } else {
            return None;
        };
        Some(Self {
            network,
            stats: DistrictStats::default(),
        })
    }

    // 小环改线只更新线路，免去外层线程池投递。实际推进仍会重验全部条件。
    pub(super) fn local_edit(&self, p: &Plant) -> bool {
        matches!(self.network, Network::Loop(_)) && p.grid.spec().links.len() <= 4096
    }

    pub(super) fn reset_stats(&mut self) {
        self.stats.rewired = false;
        self.stats.touched = 0;
    }

    // 复用授权时仍按实际时长扣燃料。燃料森林只在全供且无中间事件时驻留。
    pub(super) fn settle(&mut self, p: &mut Plant, ms: u64) -> bool {
        match &mut self.network {
            Network::Forest(forest) => forest.settle(p, ms),
            _ => true,
        }
    }

    pub(super) fn finish(&mut self, p: &mut Plant, pages: &[Page], at: Option<u64>) {
        if let Network::Forest(forest) = &mut self.network {
            forest.order(p, pages, at);
        }
    }

    pub(super) fn rewire(&mut self, p: &mut Plant, pool: &impl PageExecutor) -> bool {
        let Network::Loop(ring) = &mut self.network else {
            return false;
        };
        self.stats.rewired = ring.rewire(&p.grid, &mut p.flows, pool);
        self.stats.rewired
    }

    // 单源、等额、无局部限流。若获电且在制的恰好是前 K 台，后面无停电在制，
    // 前 K 台中任意一批同时完工都会释放足够的容量，并按序优先续批。
    // 这里只证明可以跨过自然完工，不参与拓扑编辑的满供证明。
    pub(super) fn stable_prefix(&self, pages: &[Page], limit: usize) -> bool {
        if !matches!(&self.network, Network::Tree(tree) if !tree.constrained()) {
            return false;
        }
        pages.iter().enumerate().all(|(i, page)| {
            let expected = limit.saturating_sub(i * super::WIDTH).min(super::WIDTH);
            let granted = page.grant[0] + page.grant[1];
            page.grant[0] == page.counts[0]
                && granted == expected
                && (expected == 0 || expected == super::WIDTH || page.powered_prefix(expected))
        })
    }

    pub(super) fn redistribute(
        &mut self,
        p: &mut Plant,
        pages: &mut [Page],
        pool: &impl PageExecutor,
        elapsed: u64,
        full: bool,
    ) -> Option<usize> {
        let Network::Tree(tree) = &mut self.network else {
            return None;
        };
        let mut distributed = false;
        let limit = tree.redistribute(&p.grid, &mut p.flows, |limit, adjust| {
            distributed = true;
            visit(pages, pool, |chunk| {
                for page in chunk {
                    page.prepare(elapsed, full, true);
                }
            });
            prefix(pages, limit, pool, true);
            for page in pages {
                for &(node, delta) in &page.transfers {
                    adjust(node, delta);
                }
            }
        });
        // 只有从未进入分派时才能改走完整请求路径。已改行后重复结算会发生双扣。
        assert!(!distributed || limit.is_some(), "区域授权差量与总预算不符");
        if distributed {
            self.stats.touched += tree.touched();
        }
        limit
    }

    pub(super) fn update(
        &mut self,
        p: &mut Plant,
        pages: &[Page],
        pool: &impl PageExecutor,
        ms: u64,
    ) -> Option<usize> {
        let page = |i: usize| {
            let x = &pages[i];
            (x.running.as_slice(), x.starts.as_slice(), x.dirty)
        };
        let (grant, regions, touched) = match &mut self.network {
            Network::Forest(forest) => {
                let n = forest.update(p, pages, pool, ms)?;
                (p.next_id, n, n)
            }
            Network::Tree(tree) => {
                let grant =
                    tree.update_partition(&p.grid, pages.len(), page, &mut p.flows, pool)?;
                if self.stats.regions == 0 && tree.constrained() {
                    // 共用端口按首次出现的口径限流。若同键额度不同，重排可能改变结果。
                    let mut widths = std::collections::BTreeMap::new();
                    for req in pages
                        .iter()
                        .flat_map(|pg| pg.running.iter().chain(&pg.starts))
                    {
                        let port = req.port;
                        if widths
                            .insert((port.node, port.seq), port.capacity())
                            .is_some_and(|v| v != port.capacity())
                        {
                            return None;
                        }
                    }
                }
                (grant, tree.regions(), tree.touched())
            }
            Network::Loop(ring) => {
                // 多源环流还取决于请求先后。只有全供且各行同步续批才可跨完工点复用。
                let phase = pages.first()?.phase()?;
                if !pages.iter().all(|pg| pg.phase() == Some(phase)) {
                    return None;
                }
                let grant = ring.update(&mut p.grid, pages.len(), page, &mut p.flows, pool)?;
                if grant != p.next_id {
                    return None;
                }
                (grant, ring.regions(), ring.touched())
            }
        };
        self.stats.regions = regions;
        self.stats.touched += touched;
        Some(grant)
    }
}

impl Resident {
    pub(super) fn apply(&mut self, p: &Plant, limit: usize, pool: &impl PageExecutor) {
        if limit == usize::MAX {
            let active = self
                .pages
                .iter()
                .map(|page| page.running.len())
                .sum::<usize>();
            let mut offset = [0, active];
            for page in &mut self.pages {
                page.grant = offset;
                offset[0] += page.running.len();
                offset[1] += page.starts.len();
            }
            visit(&mut self.pages, pool, |pages| {
                for page in pages {
                    page.individual(&p.flows.loads);
                }
            });
            return;
        }
        prefix(&mut self.pages, limit, pool, false);
    }
}

fn prefix(pages: &mut [Page], limit: usize, pool: &impl PageExecutor, report: bool) {
    let active: usize = pages.iter().map(|p| p.counts[0]).sum();
    let mut left = [active.min(limit), limit.saturating_sub(active)];
    for page in &mut *pages {
        page.grant = [left[0].min(page.counts[0]), left[1].min(page.counts[1])];
        left[0] -= page.grant[0];
        left[1] -= page.grant[1];
    }
    visit(pages, pool, |pages| {
        for page in pages {
            page.prefix(report);
        }
    });
}

impl Plant {
    /// 最近一次推进所用的电气区域。普通事件路径返回空。
    pub fn district_stats(&self) -> Option<DistrictStats> {
        self.resident.as_ref().map(|r| r.dispatch.stats)
    }
}
