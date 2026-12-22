//! 先判定谁有电，再一次算出全网流量；名单没变就沿用上次的流量。
//!
//! 每批完工都会把这台设备的申请挪到队尾。先后决定不够分时谁停电，但名单定下之后，
//! 每台电源出多少、每条电缆走多少也就定了，与先后无关。所以这里先快速判定名单，
//! 名单和供给都没变时直接沿用上次的流量，不必为换了先后的同一组申请重算整张电网。
//!
//! 停电原因例外：完整求解报的是轮到它时的瓶颈，这里报的是名单上的都分完之后的瓶颈，
//! 才不随先后变。结果不取决于上次算过什么，读档或换推进步长都一样。

use super::tree::{Grants, Tree};
use super::ScheduledFlow;
use crate::{
    Allocation, Allocator, Grid, LoadReq, PageExecutor, Port, Power, TermStatus, Wait, MAX_TIER,
};
use std::collections::BTreeMap;
use std::sync::Weak;

/// 电源少的电网重算很便宜，照旧整张求解。
const MIN_SOURCES: usize = 64;

/// 单张电网的分电入口。除停电原因外，结果与 [`ScheduledFlow`] 逐项相同。
#[derive(Default)]
pub struct SteadyFlow {
    plan: ScheduledFlow,
    layout: Weak<()>,
    /// 这张电网能不能先判名单。
    split: bool,
    source: Weak<()>,
    /// 电网此刻的供给，按端口上限截断：油箱和电池只要还够满功率，存量变化就不算变。
    supply: Vec<(Power, Power)>,
    /// 折叠树每个节点上的供给之和。
    offered: Vec<i64>,
    /// 上次没分到电的节点。只用来猜从哪一项起要逐项判定，猜错只会慢，不会错。
    lost: Vec<bool>,
    last: Option<Last>,
}

struct Last {
    served: Vec<i64>,
    flows: Allocation,
    /// 在哪个节点申请会因为什么供不上。供不上时那里能拿到的电都已试过，所以与要多少无关。
    reasons: BTreeMap<usize, Wait>,
}

impl SteadyFlow {
    /// 分一次电。`loads` 按先后排列，前面的先得。
    pub fn allocate(
        &mut self,
        grid: &Grid,
        allocator: &dyn Allocator,
        loads: &[LoadReq],
        pool: &impl PageExecutor,
    ) -> Allocation {
        if !loads.is_empty()
            && allocator.supports_scheduled_flow()
            && allocator.supports_ranked_trees()
        {
            if let Some(out) = self.settle(grid, loads) {
                return out;
            }
        }
        self.plan.allocate(grid, allocator, loads, pool)
    }

    fn settle(&mut self, grid: &Grid, loads: &[LoadReq]) -> Option<Allocation> {
        let layout = grid.layout_token();
        let mut stale = !self.layout.ptr_eq(&layout);
        let tree = self.plan.tree(grid);
        if stale {
            self.layout = layout;
            self.split = tree.as_ref().is_some_and(|t| t.forks()) && splits(grid);
        }
        let tree = tree.filter(|_| self.split)?;
        stale |= tree.fold(loads, grid.spec().links.len());
        let source = grid.supply_token();
        if stale || !self.source.ptr_eq(&source) {
            let supply = supply(grid);
            if stale || supply != self.supply {
                self.last = None;
                self.source = Weak::new();
                self.supply.clear();
                self.offered = tree.supply(&grid.allocation_input(&[]))?;
                self.supply = supply;
            }
            self.source = source;
        }
        let topo = grid.topology();
        let lost = |load: &LoadReq| self.lost.get(load.port.node) == Some(&true);
        // 深树上逐项判定要沿很长的父链走，不如交回完整求解，它另有对付深树的办法。
        // 所以只试一次人人有电，那时也没有停电原因可言，换不换规则都一样。
        let deep = tree.is_deep();
        let sure = match loads.iter().position(lost) {
            Some(first) if !deep => first,
            _ => loads.len(),
        };
        let mut grants = match tree.grants(topo, loads, &self.offered, sure) {
            None if !deep => tree.grants(topo, loads, &self.offered, 0)?,
            grants => grants?,
        };
        let known = self.last.as_ref().is_some_and(|last| {
            let known = |&i: &usize| last.reasons.contains_key(&loads[i].port.node);
            last.served == grants.served && grants.short.iter().all(known)
        });
        if !known {
            self.last = Some(Last::solve(tree, grid, loads, &mut grants)?);
            self.lost.clear();
            self.lost.resize(grid.spec().nodes, false);
            for &i in &grants.short {
                self.lost[loads[i].port.node] = true;
            }
        }
        let last = self.last.as_ref()?;
        for &i in &grants.short {
            grants.loads[i].wait = last.reasons[&loads[i].port.node];
        }
        Some(Allocation {
            loads: grants.loads,
            ..last.flows.clone()
        })
    }
}

impl Last {
    fn solve(tree: &mut Tree, grid: &Grid, loads: &[LoadReq], grants: &mut Grants) -> Option<Self> {
        // 每个节点只问一次。端口额度判名单时已经够，这里各用一个够宽的端口，
        // 免得互相占额度，或者答案取决于由哪一份申请来问。
        let places: BTreeMap<_, _> = (grants.short.iter())
            .map(|&i| (loads[i].port.node, loads[i]))
            .collect();
        let mut asked: Vec<_> = places.into_values().collect();
        for (id, load) in asked.iter_mut().enumerate() {
            load.id = id;
            load.port = Port {
                node: load.port.node,
                tier: MAX_TIER,
                width: u8::MAX,
                seq: id as u32,
            };
        }
        let served = std::mem::take(&mut grants.served);
        let mut flows = tree.solve_after(&grid.allocation_input(&asked), Some(&served))?;
        let mut reasons = BTreeMap::new();
        for (load, result) in asked.iter().zip(std::mem::take(&mut flows.loads)) {
            // 名单外的竟然供得上，说明两边不一致，交回完整求解。
            debug_assert_ne!(result.wait, Wait::None);
            if result.wait == Wait::None {
                return None;
            }
            reasons.insert(load.port.node, result.wait);
        }
        Some(Self {
            served,
            flows,
            reasons,
        })
    }
}

/// 各电源此刻能出多少；各储能此刻能放多少、还能收多少。
fn supply(grid: &Grid) -> Vec<(Power, Power)> {
    let spec = grid.spec();
    let sources = spec.sources.iter().enumerate().map(|(i, s)| {
        let most = s.max_output.min(s.port.capacity());
        (grid.source_available(i).min(most), 0)
    });
    let stores = spec.stores.iter().enumerate().map(|(i, s)| {
        let (held, most) = (grid.stored(i), s.port.capacity());
        (held.min(most), (s.capacity - held).min(most))
    });
    sources.chain(stores).collect()
}

/// 只数还接着的电源和储能：拆掉的只留编号，重开存档后就没有了，不能影响走哪条规则。
/// 多端口储能的几个口共用限额，名单要靠完整求解。
fn splits(grid: &Grid) -> bool {
    let (spec, topo) = (grid.spec(), grid.topology());
    let live = topo.source_status.iter();
    live.filter(|&&s| s == TermStatus::Ok).count() >= MIN_SOURCES
        && !(spec.stores.iter().zip(&topo.store_status))
            .any(|(s, &status)| s.shared.is_some() && status == TermStatus::Ok)
}
