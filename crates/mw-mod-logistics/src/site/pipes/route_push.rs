//! 调度网的外送：抽出与清扫模块把节点容器里的货往收货点送，没人要就送兜底点。

use super::node_flight::travel_ms;
use super::route::RouteSet;
use super::*;
use mw_logistics::belt::PACKET;
use mw_pathfind::logistics_routed_pipes_later::{nearest_sink, Plug};
use mw_pathfind::supply::{choose_sink, Sink};

/// 收货点的容量没法问，先当作放得下，到站放不下再退回并歇一阵。
const ROOM: u32 = u32::MAX / 2;

impl RouteSet {
    /// 节点 `x` 能送往的收货点：节点编号、路径代价。收货模块要这件物品，且没歇着。
    pub(super) fn sinks_of(
        &self,
        x: usize,
        item: u32,
        at_ms: u64,
        idx: &BTreeMap<BlockPos, usize>,
    ) -> Vec<Sink> {
        let mut out = Vec::new();
        for l in &self.runs[x].links {
            let Some(&d) = idx.get(&l.to) else { continue };
            if self.runs[d].full_until > at_ms || !l.allows(item) {
                continue;
            }
            let Some(cfg) = self.cfgs.get(&l.to) else {
                continue;
            };
            if let Some(s) = cfg.node.sink(item, ROOM, 0, travel_ms(&l.path, 0)) {
                out.push(Sink { id: d as u32, ..s });
            }
        }
        out
    }

    /// 兜底点：只在没有收货点要时接货，容器里这种物品加上来货不超过容量。
    pub(super) fn terminus_for(
        &self,
        x: usize,
        item: u32,
        n: u32,
        at_ms: u64,
        idx: &BTreeMap<BlockPos, usize>,
    ) -> Option<usize> {
        self.runs[x]
            .links
            .iter()
            .filter_map(|l| {
                let d = *idx.get(&l.to)?;
                if self.runs[d].full_until > at_ms || !l.allows(item) {
                    return None;
                }
                let cap = self
                    .cfgs
                    .get(&l.to)?
                    .node
                    .plugs()
                    .iter()
                    .find_map(|p| match p {
                        Plug::Terminus { capacity } => Some(*capacity),
                        _ => None,
                    })?;
                let held = self.held(d, item);
                (held
                    .saturating_add(self.on_the_way(l.to, item))
                    .saturating_add(n)
                    <= cap)
                    .then_some((travel_ms(&l.path, 0), d))
            })
            .min()
            .map(|(_, d)| d)
    }

    /// 抽出与清扫：把节点容器里的货往收货点送，没人要就送兜底点。
    pub(super) fn push_out(&mut self, x: usize, at_ms: u64, idx: &BTreeMap<BlockPos, usize>) {
        let pos = self.runs[x].pos;
        let Some(cfg) = self.cfgs.get(&pos) else {
            return;
        };
        let node = cfg.node.clone();
        let sweeps = node.plugs().contains(&Plug::Sweep);
        let extracts = node
            .plugs()
            .iter()
            .any(|p| matches!(p, Plug::Extract { .. }));
        if !sweeps && !extracts {
            return;
        }
        let contents = self.contents(x);
        let homes = |me: &Self, item: u32, n: u32| {
            !me.sinks_of(x, item, at_ms, idx).is_empty()
                || me.terminus_for(x, item, n, at_ms, idx).is_some()
        };
        let mut moves: Vec<(u32, u32, bool)> = Vec::new();
        if extracts {
            let wanted = |item: u32| if homes(self, item, 1) { u32::MAX } else { 0 };
            moves.extend(
                node.extract_plan(&contents, &wanted)
                    .into_iter()
                    .map(|(i, n)| (i, n, false)),
            );
        }
        if sweeps {
            let item = self.runs[x].sweeper.next_item(&contents);
            if let Some(item) = item.filter(|&i| homes(self, i, 1)) {
                let have = contents.iter().find(|c| c.0 == item).map_or(0, |c| c.1);
                moves.push((item, have.min(PACKET), true));
            }
        }
        for (item, n, nearest) in moves {
            let sinks = self.sinks_of(x, item, at_ms, idx);
            let pick = if nearest {
                nearest_sink(&sinks, n)
            } else {
                choose_sink(&sinks, n)
            };
            let d = pick
                .map(|id| id as usize)
                .or_else(|| self.terminus_for(x, item, n, at_ms, idx));
            if let Some(d) = d {
                self.ship(x, d, item, n, at_ms);
            }
        }
    }
}

impl RouteSet {
    /// 节点 `cell` 能到的供货点里，每种物品超出保留量的件数，合并后按物品编号排。
    pub(super) fn catalog(&self, cell: BlockPos) -> Vec<(u32, u32)> {
        let idx = self.index();
        let Some(&r) = idx.get(&cell) else {
            return Vec::new();
        };
        let mut offers: Vec<(u32, u32)> = Vec::new();
        for l in &self.runs[r].links {
            let (Some(&s), Some(cfg)) = (idx.get(&l.to), self.cfgs.get(&l.to)) else {
                continue;
            };
            for (item, have) in self.contents(s) {
                if !l.allows(item) {
                    continue;
                }
                if let Some(src) = cfg.node.source(item, have, 0, 0) {
                    offers.push((item, src.have.saturating_sub(src.reserve)));
                }
            }
        }
        let mut desk = mw_pathfind::logistics_routed_pipes_later::DeskBlock::default();
        desk.refresh(&offers);
        desk.list()
    }
}
