//! A lone generator sharing its cable node with loads has no path choices.
//! Remove only those isolated, store-free nodes from the general routing graph.
//! Preserve indices of the remaining links/stores and source priority ties.

use super::PAGE;
use crate::{
    build_topology, AllocInput, Allocation, Allocator, FlowAllocator, Grid, GridSpec, LoadReq,
    LoadResult, PageExecutor, Power, TermStatus, Topology, Wait,
};

const OTHER: usize = usize::MAX;
const EMPTY: usize = usize::MAX - 1;

pub(super) struct Islands {
    source: Vec<usize>,
    compact: Vec<usize>,
    spec: GridSpec,
    topo: Topology,
    source_ids: Vec<usize>,
    limits: Vec<Power>,
}

impl Islands {
    pub fn build(grid: &Grid) -> Option<Self> {
        let spec = grid.spec();
        // Removed sources keep their index until the save is reopened. They must
        // not decide which plan runs, or a reload could change what is reported.
        let live = (grid.topology().source_status.iter())
            .filter(|&&s| s == TermStatus::Ok)
            .count();
        if live < 256 || spec.links.len() > live {
            return None;
        }
        let mut source = vec![EMPTY; spec.nodes];
        for edge in &spec.links {
            source[edge.a] = OTHER;
            source[edge.b] = OTHER;
        }
        for store in &spec.stores {
            if let Some(i) = source.get_mut(store.port.node) {
                *i = OTHER;
            }
        }
        for (id, s) in spec.sources.iter().enumerate() {
            if let Some(i) = source.get_mut(s.port.node) {
                *i = if *i == EMPTY { id } else { OTHER };
            }
        }
        let isolated = source.iter().filter(|&&i| i < EMPTY).count();
        if isolated < live / 2 {
            return None;
        }
        let mut nodes = 0;
        let compact: Vec<_> = source
            .iter()
            .map(|&i| {
                if i == OTHER {
                    nodes += 1;
                    nodes - 1
                } else {
                    OTHER
                }
            })
            .collect();
        let map = |node| compact.get(node).copied().unwrap_or(OTHER);
        let mut small = GridSpec {
            nodes,
            links: spec.links.clone(),
            stores: spec.stores.clone(),
            sources: Vec::new(),
        };
        for edge in &mut small.links {
            edge.a = map(edge.a);
            edge.b = map(edge.b);
        }
        for store in &mut small.stores {
            store.port.node = map(store.port.node);
        }
        let mut source_ids = Vec::new();
        for (id, &s) in spec.sources.iter().enumerate() {
            if source.get(s.port.node) != Some(&id) {
                let mut copy = s;
                copy.port.node = map(s.port.node);
                small.sources.push(copy);
                source_ids.push(id);
            }
        }
        let topo = build_topology(&small);
        Some(Self {
            source,
            compact,
            spec: small,
            topo,
            source_ids,
            limits: vec![0; spec.sources.len()],
        })
    }

    pub fn solve(
        &mut self,
        grid: &Grid,
        loads: &[LoadReq],
        pool: &impl PageExecutor,
    ) -> Option<Allocation> {
        let mut results = vec![
            LoadResult {
                id: OTHER,
                granted: 0,
                wait: Wait::None
            };
            loads.len()
        ];
        let classify = |base: usize, page: &mut [LoadResult]| {
            for (out, load) in page.iter_mut().zip(&loads[base..]) {
                let status = grid.topology().load_status(load);
                if status != TermStatus::Ok {
                    out.wait = Wait::Status(status);
                    continue;
                }
                let id = self.source[load.port.node];
                if id < EMPTY {
                    let s = &grid.spec().sources[id];
                    out.id = id;
                    out.granted = grid
                        .source_available(id)
                        .min(s.max_output)
                        .min(s.port.capacity())
                        .min(load.port.capacity());
                }
            }
        };
        // 分类只读几列。少于四页时，从调用线程来回投递比直接扫完更贵。
        if loads.len() < 4 * PAGE {
            classify(0, &mut results);
        } else {
            pool.for_each(&mut results, PAGE, classify);
        }
        let mut source_out = vec![0_u64; grid.spec().sources.len()];
        let mut other = Vec::new();
        for (i, (out, req)) in results.iter_mut().zip(loads).enumerate() {
            let source = out.id;
            out.id = req.id;
            if out.wait != Wait::None {
                continue;
            }
            if source == OTHER {
                let mut copy = *req;
                copy.port.node = self.compact[req.port.node];
                copy.id = i;
                other.push(copy);
                continue;
            }
            // Total demand on this generator fits even the narrowest port.
            // This proves safety for repeated (node, seq) keys in any order.
            if req.demand == 0 {
                return None;
            }
            let sum = &mut source_out[source];
            let limit = &mut self.limits[source];
            *limit = if *sum == 0 {
                out.granted
            } else {
                (*limit).min(out.granted)
            };
            *sum = sum.checked_add(req.demand)?;
            if *sum > *limit {
                return None;
            }
            out.granted = req.demand;
        }
        let mut remaining = self.remaining(grid, &other);
        for out in &remaining.loads {
            // A remote generator can mask a local bottleneck. Recompute any
            // ambiguous failure in the original global priority order.
            if matches!(out.wait, Wait::Link(_) | Wait::SourceShort) {
                return None;
            }
            results[out.id] = LoadResult {
                id: loads[out.id].id,
                ..*out
            };
        }
        for (&i, &p) in self.source_ids.iter().zip(&remaining.source_out) {
            source_out[i] = p;
        }
        remaining.loads = results;
        remaining.source_out = source_out;
        Some(remaining)
    }

    fn remaining(&self, grid: &Grid, loads: &[LoadReq]) -> Allocation {
        if loads.is_empty() && self.spec.stores.is_empty() {
            return Allocation {
                link_used: vec![0; self.spec.links.len()],
                ..Default::default()
            };
        }
        let input = AllocInput {
            spec: &self.spec,
            topo: &self.topo,
            source_avail: self
                .source_ids
                .iter()
                .map(|&i| grid.source_available(i))
                .collect(),
            store_avail: (0..self.spec.stores.len())
                .map(|i| grid.stored(i))
                .collect(),
            store_room: self
                .spec
                .stores
                .iter()
                .enumerate()
                .map(|(i, s)| s.capacity - grid.stored(i))
                .collect(),
            loads,
        };
        FlowAllocator.allocate(&input)
    }
}
