//! 电缆部分的节点与链路。坐标有序，平移任一方向后仍有序，因此相邻格用游标单向扫过即可，
//! 不必逐格查树。编号规则与链路次序见 [`CableMap::network`]。
use super::{CableKind, CableMap, Network};
use crate::bodies::Bodies;
use mw_power::{Link, LinkKind};
use mw_world::{BlockPos, ChunkPos, Face, CHUNK_SIZE};
use std::collections::BTreeMap;
use std::ops::RangeInclusive;

mod splice;
pub(super) use splice::{Kept, Touched};

/// 每格依次看的正向邻格，决定链路次序。
const AHEAD: [Face; 3] = [Face::PosX, Face::PosY, Face::PosZ];

fn cable_link((a, from): (usize, &CableKind), (b, to): (usize, &CableKind)) -> Link {
    Link {
        a,
        b,
        kind: LinkKind::Cable {
            rated_tier: from.rated_tier.min(to.rated_tier),
        },
        capacity: from.capacity.min(to.capacity),
    }
}

/// 按坐标升序排列的电缆，下标即节点编号。
#[derive(Clone, Debug, Default)]
pub(crate) struct CableIndex(Vec<BlockPos>);

impl CableIndex {
    /// 该格电缆的节点。
    pub(super) fn get(&self, pos: BlockPos) -> Option<usize> {
        self.0.binary_search(&pos).ok()
    }

    pub(super) fn len(&self) -> usize {
        self.0.len()
    }

    fn cursor(&self) -> Cursor<'_> {
        Cursor {
            cells: &self.0,
            at: 0,
        }
    }
}

/// 查询坐标须单调不减。每次从上一处向前倍增查找，总代价不超过一次线性扫描的常数倍。
struct Cursor<'a> {
    cells: &'a [BlockPos],
    at: usize,
}

impl Cursor<'_> {
    fn seek(&mut self, pos: BlockPos) -> Option<usize> {
        let mut step = 1;
        while self.cells.get(self.at + step).is_some_and(|&p| p <= pos) {
            self.at += step;
            step *= 2;
        }
        let end = (self.at + step).min(self.cells.len());
        self.at += self.cells[self.at..end].partition_point(|&p| p < pos);
        (self.cells.get(self.at) == Some(&pos)).then_some(self.at)
    }
}

/// 该区块全部格子所在的坐标区间。区间内仍会夹有其他区块的格子。
pub(super) fn chunk_span(c: ChunkPos) -> RangeInclusive<BlockPos> {
    let first = c.origin();
    first..=first.offset([CHUNK_SIZE - 1; 3])
}

/// 一次完整接线的中间结果。
pub(super) struct Build {
    pub(super) net: Network,
    pub(super) index: CableIndex,
    /// 已配对且接入电网的远程站。
    pub(super) stations: BTreeMap<BlockPos, usize>,
}

impl CableMap {
    fn cable_index(&self) -> CableIndex {
        CableIndex(self.wires.at.keys().copied().collect())
    }

    fn cable_links(&self, index: &CableIndex) -> Vec<Link> {
        let kinds: Vec<&CableKind> = self.wires.at.values().collect();
        let open: Vec<bool> = if self.switches.any_open() {
            index.0.iter().map(|&p| self.switches.is_open(p)).collect()
        } else {
            Vec::new()
        };
        let cut = |i: usize| open.get(i).copied().unwrap_or(false);
        let mut ahead = AHEAD.map(|_| index.cursor());
        let mut links = Vec::with_capacity(index.len());
        for (a, pos) in index.0.iter().enumerate() {
            for (face, cursor) in AHEAD.into_iter().zip(&mut ahead) {
                let Some(b) = cursor.seek(pos.neighbor(face)) else {
                    continue;
                };
                if cut(a) || cut(b) {
                    continue;
                }
                links.push(cable_link((a, kinds[a]), (b, kinds[b])));
            }
        }
        links
    }

    /// `bodies` 给出多格机器的其余各格：主格没挨着电缆时，再看这些格子。
    pub(super) fn build_network(&self, terminals: &[BlockPos], bodies: &Bodies) -> Build {
        // 开关拉开或又有改动时，留存的部分不再作数。
        let current = self.wires.touched.is_empty() && !self.switches.any_open();
        let Kept { index, mut links } = self
            .kept
            .as_ref()
            .filter(|_| current)
            .cloned()
            .unwrap_or_else(|| {
                let index = self.cable_index();
                let links = self.cable_links(&index);
                Kept { index, links }
            });
        links.extend(self.transformers.links(&index, &self.wires.at));
        links.extend(self.diodes.links(&index, &self.wires.at));
        let bus = self.bus.nodes(index.len());
        let mut nodes = index.len() + bus.len();
        let mut sorted = terminals.to_vec();
        sorted.sort();
        let mut sides = Face::ALL.map(|_| index.cursor());
        let mut loose = std::collections::BTreeSet::new();
        let mut attach: std::collections::BTreeMap<_, _> = sorted
            .into_iter()
            .map(|pos| {
                let mut around = Face::ALL.into_iter().zip(&mut sides);
                let found = around.find_map(|(f, cursor)| cursor.seek(pos.neighbor(f)));
                let touch = |c: BlockPos| Face::ALL.iter().find_map(|&f| index.get(c.neighbor(f)));
                let found = found.or_else(|| bodies.cells(pos).find_map(touch));
                let node = found.unwrap_or_else(|| {
                    loose.insert(pos);
                    nodes += 1;
                    nodes - 1
                });
                (pos, node)
            })
            .collect();
        let driven = self.drives.couple(&loose, bodies, &mut attach);
        let (bus_links, stations) = self.bus.links(&index, &bus, &attach);
        links.extend(bus_links);
        Build {
            net: Network {
                nodes,
                links,
                attach,
                driven,
            },
            index,
            stations,
        }
    }
}

#[cfg(test)]
mod tests;
