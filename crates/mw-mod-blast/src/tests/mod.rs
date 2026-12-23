//! 用一个小世界核对冲击波的规则。
mod chain;
mod codec;
mod crowd;
mod entity;
mod far;
mod loading;
mod shape;

use crate::cell::{BlastRead, Cell, CellKind, ChunkCells};
use crate::page::local;
use crate::{BlastState, Blown, Pos, STEP_MS};
use mw_runtime::{coord, Coord};
use std::collections::{BTreeMap, BTreeSet};

const DIRT: Cell = Cell::new(14, CellKind::Breakable);
const STONE: Cell = Cell::new(22, CellKind::Breakable);

/// 边长 `2 * half` 的世界，`y < 0` 是石头，以上是空气，再叠上单独改过的格子。
struct Land {
    half: i32,
    /// 整个世界的水平中心。
    center: Coord,
    over: BTreeMap<Pos, Cell>,
    /// 暂时没加载的区块。
    away: BTreeSet<Pos>,
}

impl Land {
    fn new(half: i32) -> Self {
        Self::at(0, half)
    }

    /// 同样的世界挪到 `x = z = center`（须是区块边长的整数倍）。
    fn at(center: Coord, half: i32) -> Self {
        Self {
            center,
            half,
            over: BTreeMap::new(),
            away: BTreeSet::new(),
        }
    }

    fn charge(&mut self, sites: &[Pos]) {
        self.over.extend(sites.iter().map(|&p| (p, Cell::CHARGE)));
    }

    fn write(&mut self, blown: &Blown) {
        for &p in blown.fired.iter().chain(&blown.broken) {
            // 没加载的地方写不进去。
            if self.cell(p).is_some() {
                self.over.insert(p, Cell::AIR);
            }
        }
    }

    /// 推进到 `now` 并写进世界，几步的产出并成一份。
    fn step(&mut self, s: &mut BlastState, now: u64) -> Blown {
        let mut all = Blown::default();
        for blown in s.advance(self, now) {
            self.write(&blown);
            all.fired.extend(blown.fired);
            all.broken.extend(blown.broken);
            all.armed.extend(blown.armed);
        }
        all
    }

    /// 再往前推进 `ms` 毫秒。
    fn tick(&mut self, s: &mut BlastState, ms: u64) -> Blown {
        let now = s.now_ms() + ms;
        self.step(s, now)
    }

    /// 推进到全部炸完，返回炸掉的格子数、起爆数和用掉的步数。
    fn run(&mut self, s: &mut BlastState, ms: u64) -> (usize, usize, u32) {
        let (mut broken, mut fired, mut calls) = (0, 0, 0);
        while !s.is_idle() {
            let out = self.tick(s, ms);
            broken += out.broken.len();
            fired += out.fired.len();
            calls += 1;
            assert!(calls < 10_000, "炸不完");
        }
        (broken, fired, calls)
    }
}

impl BlastRead for Land {
    fn cell(&self, p: Pos) -> Option<Cell> {
        let local = [p[0] - self.center, p[1], p[2] - self.center];
        if local
            .iter()
            .any(|v| *v < coord(-self.half) || *v >= coord(self.half))
        {
            return None;
        }
        if self.away.contains(&p.map(|v| v >> 4)) {
            return None;
        }
        let ground = if p[1] < 0 { STONE } else { Cell::AIR };
        Some(self.over.get(&p).copied().unwrap_or(ground))
    }

    fn chunk(&self, c: Pos, out: &mut ChunkCells) -> bool {
        let o = c.map(|v| v * 16);
        for (i, cell) in out.iter_mut().enumerate() {
            let l = local(i);
            match self.cell([o[0] + coord(l[0]), o[1] + coord(l[1]), o[2] + coord(l[2])]) {
                Some(v) => *cell = v,
                None => return false,
            }
        }
        true
    }
}

fn cube(n: i32, at: Pos) -> Vec<Pos> {
    let axis = 0..n;
    axis.clone()
        .flat_map(|x| (0..n).flat_map(move |y| (0..n).map(move |z| [x, y, z])))
        .map(|p| {
            [
                at[0] + coord(p[0]),
                at[1] + coord(p[1]),
                at[2] + coord(p[2]),
            ]
        })
        .collect()
}

fn fire(land: &Land, sites: &[Pos]) -> BlastState {
    let mut s = BlastState::at(0);
    assert_eq!(s.ignite(land, sites, STEP_MS), sites.len());
    s
}
