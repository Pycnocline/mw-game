//! 供电区按优先级顺次承接功率区间。负载允许跨区取电。环上的一次断线只改变
//! 公共环流，若每个授权前缀均不会使剩余线路过载，所有供电区保持原分配。
use crate::{Allocation, Grid, LoadReq, PageExecutor, Power, Ring};
use std::sync::{Arc, Weak};

const LINK_PAGE: usize = 4096;

/// 等额负载的环网分配窗口。每个非零出力电源对应一段连续的需求（按功率计）。
#[derive(Default)]
pub struct RegionalLoop {
    window: Option<Window>,
    regions: usize,
    touched: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Gap {
    Edge(usize),
    Block([usize; 2]),
}

struct Window {
    ring: Ring,
    graph: Weak<[u8]>,
    open: bool,
    last: Option<Gap>,
    spare: Vec<Power>,
    supply: Weak<()>,
    published: Weak<Allocation>,
    lengths: Vec<(usize, usize)>,
    granted: usize,
}

impl RegionalLoop {
    /// 使用流分配器，需先检查 supports_flow_windows、supports_mesh_windows，
    /// 多源还要检查 supports_multi_source_windows。每页提供在制、待开工、脏标记，
    /// 先排所有页的在制再排所有页的开工，忽略输入 id。上次成功后页内任何变化
    /// 都须标脏（包含等长换序）。返回已批准的前缀长度。不能证明时清空窗口，
    /// 保留原输出并返回 None，此时须走完整分配路径。
    pub fn update<'a>(
        &mut self,
        grid: &mut Grid,
        count: usize,
        page: impl Fn(usize) -> (&'a [LoadReq], &'a [LoadReq], bool) + Sync,
        out: &mut Arc<Allocation>,
        pool: &impl PageExecutor,
    ) -> Option<usize> {
        if let Some(w) = &self.window {
            let unchanged = w.lengths.len() == count
                && w.lengths.iter().enumerate().all(|(i, n)| {
                    let (active, pending, dirty) = page(i);
                    !dirty && *n == (active.len(), pending.len())
                });
            let granted = w.granted;
            if unchanged && self.rewire(grid, out, pool) {
                return Some(granted);
            }
        }
        *self = Self::default();

        let mut lengths = Vec::with_capacity(count);
        let mut n = 0_usize;
        for i in 0..count {
            let (active, pending, _) = page(i);
            lengths.push((active.len(), pending.len()));
            n = n.checked_add(active.len())?.checked_add(pending.len())?;
        }
        let mut loads = Vec::with_capacity(n);
        for pending in [false, true] {
            for i in 0..count {
                let (a, b, _) = page(i);
                loads.extend_from_slice(if pending { b } else { a });
            }
        }
        for (id, req) in loads.iter_mut().enumerate() {
            req.id = id;
        }
        let (report, ring) = grid.allocate_mesh(&loads)?;
        let granted = report.loads.partition_point(|l| l.granted != 0);
        self.regions = report.source_out.iter().filter(|&&v| v != 0).count();
        self.touched = self.regions;
        *out = Arc::new(report);
        // 冷启动时已是开环仍能精确分配。只有见过完整环才能证明跨缺口复用。
        if let (Some(ring), Some(cycle)) = (ring, &grid.cycle) {
            self.window = Some(Window {
                ring,
                graph: cycle.key(),
                supply: grid.supply_token(),
                open: false,
                last: None,
                spare: Vec::new(),
                published: Arc::downgrade(out),
                lengths,
                granted,
            });
        }
        Some(granted)
    }

    /// 调用方已证明负载和优先序仍与上次分配相同。只接受同一闭环一次断开
    /// （一条边或整个无端口的电缆块）及原样装回。验证失败时不修改输出。
    pub fn rewire(
        &mut self,
        grid: &Grid,
        out: &mut Arc<Allocation>,
        pool: &impl PageExecutor,
    ) -> bool {
        let (Some(w), Some(cycle)) = (&mut self.window, &grid.cycle) else {
            return false;
        };
        if !w.published.ptr_eq(&Arc::downgrade(out))
            || !w.supply.ptr_eq(&grid.supply_token())
            || !w.graph.ptr_eq(&cycle.key())
        {
            return false;
        }
        let gap = match (cycle.cut(), grid.detached_edges()) {
            (Some(i), None) if w.ring.can_open(i) => Some(Gap::Edge(i)),
            (None, Some(e)) if w.ring.can_unplug(e) => Some(Gap::Block(e)),
            (None, None) => None,
            _ => return false,
        };
        self.touched = 0;
        let swap = w.open != gap.is_some();
        if !swap && (!w.open || w.last == gap) {
            return true;
        }

        // 去掉自身的弱观察，独占时连分配头都无需更换。仍有旧读者时按需复制。
        w.published = Weak::new();
        let usage = &mut Arc::make_mut(out).link_used;
        if swap {
            // 闭环和最近缺口往返只交换缓冲区。直接从一个缺口切到另一个时保留闭环。
            std::mem::swap(usage, &mut w.spare);
            w.open = gap.is_some();
        }
        if let Some(gap) = gap.filter(|&g| Some(g) != w.last) {
            match gap {
                Gap::Block(edges) => w.ring.write_unplugged(edges, usage, pool, LINK_PAGE),
                Gap::Edge(i) => w.ring.write_usage(Some(i), usage, pool, LINK_PAGE),
            }
            .expect("checked single cycle edit");
            w.last = Some(gap);
        }
        w.published = Arc::downgrade(out);
        true
    }

    /// 最近一次分配有出力的供电区数。
    pub fn regions(&self) -> usize {
        self.regions
    }

    /// 最近一次成功更新重新分配的供电区数。只发布线路变化时为零。
    pub fn touched(&self) -> usize {
        self.touched
    }
}
