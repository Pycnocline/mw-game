//! 调度网的运行：每个规划周期里，先满足各节点的请求（维持、下单），再让抽出与清扫模块往外送。
//!
//! 取货和发货在同一时刻完成：货从源容器取出就成为一包在途货，不会同时算在两处。
//! 每个节点每周期最多发一个包（[`PACKET`] 件）应答请求，没发完的下个周期再来，
//! 维持模块会扣掉在途量，所以不会重复请求。

use super::node_flight::{travel_ms, Flight};
use super::route::{RouteRun, RouteSet, FULL_BACKOFF_MS, ROUTE_INTERVAL_MS};
use super::*;
use mw_logistics::belt::PACKET;
use mw_logistics::Stack;
use mw_pathfind::logistics_routed_pipes::Module;
use mw_pathfind::logistics_routed_pipes_later::{Failure, Plug};
use mw_pathfind::supply::{maintain_request, plan_supply, Source};

impl RouteSet {
    pub(super) fn index(&self) -> BTreeMap<BlockPos, usize> {
        self.runs
            .iter()
            .enumerate()
            .map(|(i, r)| (r.pos, i))
            .collect()
    }

    pub(super) fn held(&self, i: usize, item: u32) -> u32 {
        let store = self.runs[i].store.read().unwrap_or_else(|e| e.into_inner());
        store.held(item).unwrap_or(0)
    }

    pub(super) fn on_the_way(&self, dest: BlockPos, item: u32) -> u32 {
        self.runs
            .iter()
            .flat_map(|r| &r.flights)
            .filter(|f| f.dest == dest && f.stack.item == item)
            .map(|f| f.stack.count)
            .sum()
    }

    /// 容器里每种物品的件数，按物品编号排。最多看 64 种。
    pub(super) fn contents(&self, i: usize) -> Vec<(u32, u32)> {
        let store = self.runs[i].store.read().unwrap_or_else(|e| e.into_inner());
        let mut seen: Vec<u32> = Vec::new();
        let mut out = Vec::new();
        while seen.len() < 64 {
            let Some(s) = store.peek(&|k| !seen.contains(&k)) else {
                break;
            };
            seen.push(s.item);
            out.push((s.item, store.held(s.item).unwrap_or(s.count)));
        }
        out.sort_unstable();
        out
    }

    pub(super) fn take_n(&self, i: usize, item: u32, n: u32) -> u32 {
        let mut store = self.runs[i]
            .store
            .write()
            .unwrap_or_else(|e| e.into_inner());
        let mut got = 0;
        while got < n {
            match store.take(n - got, &|k| k == item) {
                Some(s) => got += s.count,
                None => break,
            }
        }
        got
    }

    /// 从 `s` 取 `n` 件 `item`，发往 `d`。返回真正发出的件数。
    pub(super) fn ship(&mut self, s: usize, d: usize, item: u32, n: u32, at_ms: u64) -> u32 {
        let dest = self.runs[d].pos;
        let Some(path) = self.runs[s]
            .links
            .iter()
            .find(|l| l.to == dest)
            .map(|l| l.path.clone())
        else {
            return 0;
        };
        let got = self.take_n(s, item, n);
        if got > 0 {
            let src = self.runs[s].pos;
            self.note_sent(at_ms, src, got);
            self.runs[s].flights.push(Flight {
                dest,
                stack: Stack { item, count: got },
                depart_ms: at_ms,
                arrive_ms: at_ms + travel_ms(&path, 0),
                path: path.iter().map(|&(p, _)| p).collect(),
            });
        }
        got
    }

    /// 一个规划周期。节点按坐标顺序处理，所以结果与调用方式无关。
    pub(super) fn plan(&mut self, at_ms: u64) {
        let idx = self.index();
        let mut budget = vec![PACKET; self.runs.len()];
        for r in 0..self.runs.len() {
            self.serve(r, at_ms, &idx, &mut budget);
        }
        for x in 0..self.runs.len() {
            self.push_out(x, at_ms, &idx);
        }
        self.settle_book(at_ms);
    }

    /// 满足节点 `r` 的维持和下单。
    pub(super) fn serve(
        &mut self,
        r: usize,
        at_ms: u64,
        idx: &BTreeMap<BlockPos, usize>,
        budget: &mut [u32],
    ) {
        let pos = self.runs[r].pos;
        let Some(cfg) = self.cfgs.get(&pos) else {
            return;
        };
        let wants: Vec<(u32, u32)> = cfg
            .node
            .plugs()
            .iter()
            .filter_map(|p| match p {
                Plug::Core(Module::Maintain { item, target }) => Some((*item, *target)),
                _ => None,
            })
            .collect();
        for (item, target) in wants {
            let need = maintain_request(target, self.held(r, item), self.on_the_way(pos, item));
            if need > 0 {
                self.fetch(r, item, need, at_ms, idx, budget);
            }
        }
        let orders = self.cfgs[&pos].orders.clone();
        for (item, left) in orders {
            let sent = self.fetch(r, item, left, at_ms, idx, budget);
            if let Some(c) = self.cfgs.get_mut(&pos) {
                if let Some(o) = c.orders.iter_mut().find(|o| o.0 == item) {
                    o.1 -= sent.min(o.1);
                }
                c.orders.retain(|o| o.1 > 0);
            }
        }
    }

    /// 为节点 `r` 凑 `want` 件 `item`：按路径代价找供货点，各自按预留和包预算发货。
    pub(super) fn fetch(
        &mut self,
        r: usize,
        item: u32,
        want: u32,
        at_ms: u64,
        idx: &BTreeMap<BlockPos, usize>,
        budget: &mut [u32],
    ) -> u32 {
        let pos = self.runs[r].pos;
        let mut sources: Vec<Source> = Vec::new();
        for l in &self.runs[r].links {
            let Some(&s) = idx.get(&l.to) else { continue };
            let Some(back) = self.runs[s].links.iter().find(|b| b.to == pos) else {
                continue;
            };
            if !back.allows(item) {
                continue;
            }
            let Some(cfg) = self.cfgs.get(&l.to) else {
                continue;
            };
            let have = self.held(s, item);
            if let Some(src) = cfg.node.source(item, have, 0, travel_ms(&back.path, 0)) {
                sources.push(Source {
                    id: s as u32,
                    ..src
                });
            }
        }
        let mut sent = 0;
        let plan = plan_supply(want, &sources);
        if self.runs[r].links.is_empty() {
            self.note_failed(at_ms, pos, Failure::NoRoute);
        } else if plan.is_empty() {
            self.note_failed(at_ms, pos, Failure::NoSupply);
        }
        for (sid, amount) in plan {
            let s = sid as usize;
            let n = amount.min(budget[s]);
            if n == 0 {
                continue;
            }
            let got = self.ship(s, r, item, n, at_ms);
            budget[s] -= got;
            sent += got;
        }
        sent
    }

    /// 第 `s` 个节点的第 `i` 包到站：能收的进目的地，放不下的退回源容器；
    /// 源容器也满就隔一个周期再试，货不会消失。
    pub(super) fn land(&mut self, s: usize, i: usize, at_ms: u64) {
        let f = self.runs[s].flights.remove(i);
        let dest = self.index().get(&f.dest).copied();
        let took = dest.map_or(0, |d| {
            self.runs[d]
                .store
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .give(f.stack)
        });
        if took > 0 {
            self.note_received(at_ms, f.dest, took);
        }
        if took >= f.stack.count {
            return;
        }
        self.note_failed(at_ms, f.dest, Failure::ReceiversFull);
        if let Some(d) = dest {
            self.runs[d].full_until = at_ms + FULL_BACKOFF_MS;
        }
        let rest = Stack {
            count: f.stack.count - took,
            ..f.stack
        };
        let back = self.runs[s]
            .store
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .give(rest);
        if back < rest.count {
            self.runs[s].flights.push(Flight {
                stack: Stack {
                    count: rest.count - back,
                    ..rest
                },
                arrive_ms: f.arrive_ms + ROUTE_INTERVAL_MS,
                ..f
            });
        }
    }
}

impl RouteRun {
    pub(super) fn new(
        pos: BlockPos,
        store: Shared<dyn ItemStore>,
        links: Vec<super::route::Link>,
    ) -> Self {
        Self {
            pos,
            store,
            links,
            flights: Vec::new(),
            full_until: 0,
            sweeper: Default::default(),
        }
    }
}
