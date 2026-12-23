use mw_coord::Coord;
use mw_logistics::{belt::Segment, route::Topology};
use mw_pathfind::*;
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Grid2 {
    pub segments: BTreeMap<Cell, Segment>,
    pub version: u64,
    pub shuffle: usize,
    pub promise: Option<u32>,
    pub asked: std::cell::Cell<usize>,
}

pub fn c(x: Coord, y: Coord) -> Cell {
    [x, y, 0]
}

impl Grid2 {
    pub fn install(&mut self, cell: Cell, service_ms: u32, packet: u32) {
        self.segments.insert(cell, Segment { service_ms, packet });
        self.version += 1;
    }
}
impl Graph for Grid2 {
    fn neighbors(&self, [x, y, z]: Cell, out: &mut Vec<Cell>) {
        self.asked.set(self.asked.get() + 1);
        let mut adjacent = [
            [x + 1, y, z],
            [x, y + 1, z],
            [x - 1, y, z],
            [x, y - 1, z],
            [x, y, z + 1],
            [x, y, z - 1],
        ];
        adjacent.rotate_left((self.shuffle + x.unsigned_abs() as usize) % 6);
        if self.shuffle % 2 == 1 {
            adjacent.reverse()
        }
        out.extend(
            adjacent
                .into_iter()
                .filter(|n| self.segments.contains_key(n)),
        );
    }
    fn service_ms(&self, c: Cell) -> Option<u32> {
        self.segments.get(&c).map(|s| s.service_ms)
    }
    fn packet(&self, c: Cell) -> u32 {
        self.segments[&c].packet
    }
    fn local_min_ms(&self) -> Option<u32> {
        self.promise
    }
    fn version(&self) -> u64 {
        self.version
    }
}
impl Topology for Grid2 {
    fn neighbors(&self, c: Cell, out: &mut Vec<Cell>) {
        Graph::neighbors(self, c, out)
    }
}
pub struct Dice(pub u64);
impl Dice {
    pub fn next(&mut self, n: u32) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (((self.0 >> 24) % 10_000) as u32) % n
    }
}
