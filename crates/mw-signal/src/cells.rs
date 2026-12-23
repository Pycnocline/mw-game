//! 坐标到件的稀疏表：每 16×16×16 格一块连续数组，查邻格不必逐格散列。

use crate::Cell;
use mw_coord::{coord, Coord};
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

const SIDE: usize = 16;
const VOLUME: usize = SIDE * SIDE * SIDE;

/// 六个面的步进，也是 [`crate::Part::Port`] 的面序。
pub const FACES: [Cell; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// 相邻格。坐标在边界回绕，不会溢出中断。
pub(crate) fn next(c: Cell, face: usize) -> Cell {
    let d = FACES[face];
    [
        c[0].wrapping_add(d[0]),
        c[1].wrapping_add(d[1]),
        c[2].wrapping_add(d[2]),
    ]
}

/// 按块再按格排序的键：相邻的件拿到相近的编号，推进时内存访问才连续。
pub(crate) fn near_key(c: &Cell) -> ([Coord; 3], [Coord; 3]) {
    ([c[1] >> 4, c[2] >> 4, c[0] >> 4], [c[1], c[2], c[0]])
}

/// 一格的内容，带各类件的编号。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Slot {
    Empty,
    Wire(u32),
    Driver(u32),
    Sink(u32),
    Port(u32),
}

impl Slot {
    fn pack(self) -> u32 {
        match self {
            Self::Empty => 0,
            Self::Wire(i) => (i << 3) | 1,
            Self::Driver(i) => (i << 3) | 2,
            Self::Sink(i) => (i << 3) | 3,
            Self::Port(i) => (i << 3) | 4,
        }
    }

    fn unpack(v: u32) -> Self {
        match v & 7 {
            0 => Self::Empty,
            1 => Self::Wire(v >> 3),
            2 => Self::Driver(v >> 3),
            3 => Self::Sink(v >> 3),
            _ => Self::Port(v >> 3),
        }
    }
}

/// 块坐标的散列。表只按键查，不依赖遍历顺序。
#[derive(Clone, Default)]
pub(crate) struct Mix(u64);

impl Hasher for Mix {
    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 32)
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_i32(i32::from(b));
        }
    }

    fn write_i32(&mut self, v: i32) {
        self.0 = (self.0.rotate_left(5) ^ u64::from(v as u32)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }

    fn write_i64(&mut self, v: i64) {
        self.0 = (self.0.rotate_left(5) ^ v as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
}

#[derive(Clone, Debug)]
struct Block {
    used: u32,
    slots: Box<[u32; VOLUME]>,
}

/// 稀疏格子表。
#[derive(Clone, Debug, Default)]
pub(crate) struct Cells {
    blocks: HashMap<(Coord, Coord, Coord), Block, BuildHasherDefault<Mix>>,
}

fn split(c: Cell) -> ((Coord, Coord, Coord), usize) {
    let low = |v: Coord| (v & (SIDE as Coord - 1)) as usize;
    (
        (c[0] >> 4, c[1] >> 4, c[2] >> 4),
        low(c[1]) * SIDE * SIDE + low(c[2]) * SIDE + low(c[0]),
    )
}

impl Cells {
    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    pub fn get(&self, c: Cell) -> Slot {
        let (block, i) = split(c);
        self.blocks
            .get(&block)
            .map_or(Slot::Empty, |b| Slot::unpack(b.slots[i]))
    }

    pub fn set(&mut self, c: Cell, slot: Slot) {
        let (at, i) = split(c);
        let new = slot.pack();
        if new == 0 && !self.blocks.contains_key(&at) {
            return;
        }
        let block = self.blocks.entry(at).or_insert_with(|| Block {
            used: 0,
            slots: Box::new([0; VOLUME]),
        });
        let old = std::mem::replace(&mut block.slots[i], new);
        block.used = block.used + u32::from(new != 0) - u32::from(old != 0);
        if block.used == 0 {
            self.blocks.remove(&at);
        }
    }

    /// 立方体里的非空格，升序。
    pub fn within(&self, min: Cell, side: i32) -> Vec<Cell> {
        let max = min.map(|v| v.saturating_add(coord(side - 1)));
        let inside = |c: &Cell| (0..3).all(|k| (min[k]..=max[k]).contains(&c[k]));
        let mut out = Vec::new();
        for x in min[0] >> 4..=max[0] >> 4 {
            for y in min[1] >> 4..=max[1] >> 4 {
                for z in min[2] >> 4..=max[2] >> 4 {
                    if let Some(b) = self.blocks.get(&(x, y, z)) {
                        out.extend(filled((x, y, z), b).filter(inside));
                    }
                }
            }
        }
        out.sort_unstable();
        out
    }

    /// 全部非空格，顺序不定。
    pub fn iter(&self) -> impl Iterator<Item = Cell> + '_ {
        self.blocks.iter().flat_map(|(at, b)| filled(*at, b))
    }
}

fn filled(at: (Coord, Coord, Coord), b: &Block) -> impl Iterator<Item = Cell> + '_ {
    let used = b.slots.iter().enumerate().filter(|(_, &v)| v != 0);
    used.map(move |(i, _)| {
        [
            (at.0 << 4) | (i % SIDE) as Coord,
            (at.1 << 4) | (i / (SIDE * SIDE)) as Coord,
            (at.2 << 4) | (i / SIDE % SIDE) as Coord,
        ]
    })
}
