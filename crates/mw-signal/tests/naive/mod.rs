//! 朴素参考模型：不缓存网，每步从头沿线搜索。规则按设计文档独立写成。

use mw_signal::{Cell, Change, Part};
use std::collections::{BTreeMap, BTreeSet};

const FACES: [Cell; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

pub fn add(a: Cell, b: Cell) -> Cell {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// 朴素模型：不缓存网，每步沿线搜索。
#[derive(Default)]
pub struct Model {
    pub parts: BTreeMap<Cell, Part>,
    pub out: BTreeMap<Cell, u8>,
    goal: BTreeMap<Cell, u8>,
    sink: BTreeMap<Cell, u8>,
    queue: Vec<(u64, Cell, u8)>,
    now: u64,
}

impl Model {
    pub fn place(&mut self, c: Cell, part: Option<Part>) {
        if self.parts.get(&c).copied() == part {
            return;
        }
        let gate = |p: Option<&Part>| matches!(p, Some(Part::Gate { .. } | Part::Source));
        let keep = gate(self.parts.get(&c)) && matches!(part, Some(Part::Gate { .. }));
        let level = if keep { self.out[&c] } else { 0 };
        self.queue.retain(|q| q.1 != c);
        for m in [&mut self.out, &mut self.goal, &mut self.sink] {
            m.remove(&c);
        }
        self.parts.remove(&c);
        let Some(part) = part else { return };
        self.parts.insert(c, part);
        match part {
            Part::Sink => drop(self.sink.insert(c, 0)),
            Part::Wire { .. } => {}
            _ => {
                self.out.insert(c, level);
                self.goal.insert(c, level);
            }
        }
    }

    fn net(&self, start: Cell) -> u8 {
        let kind = self.parts[&start];
        let (mut seen, mut stack, mut best) = (BTreeSet::from([start]), vec![start], 0);
        while let Some(c) = stack.pop() {
            for f in FACES {
                let n = add(c, f);
                match self.parts.get(&n) {
                    Some(p @ Part::Wire { .. }) if *p == kind => {
                        if seen.insert(n) {
                            stack.push(n);
                        }
                    }
                    Some(Part::Wire { .. }) | None => {}
                    Some(_) => best = best.max(self.given(n, c)),
                }
            }
        }
        best
    }

    /// `at` 上的件（线除外）给 `to` 格的强度。
    fn given(&self, at: Cell, to: Cell) -> u8 {
        match self.parts.get(&at) {
            Some(Part::Source) => self.out[&at],
            Some(Part::Gate { dir, .. }) if dir.from(at) == to => self.out[&at],
            _ => 0,
        }
    }

    fn seen_from(&self, at: Cell, to: Cell) -> u8 {
        match self.parts.get(&at) {
            Some(Part::Wire { .. }) => self.net(at),
            _ => self.given(at, to),
        }
    }

    pub fn step(&mut self) -> Vec<Change> {
        for (t, c, v) in std::mem::take(&mut self.queue) {
            if t == self.now {
                self.out.insert(c, v);
            } else {
                self.queue.push((t, c, v));
            }
        }
        let mut changes = Vec::new();
        for (&c, &part) in &self.parts {
            match part {
                Part::Gate { op, dir, delay } => {
                    let [a, l, r] = [2, 3, 1].map(|q| self.seen_from(dir.turned(q).from(c), c));
                    let held = self.goal[&c];
                    let v = op.eval(a, l, r, held);
                    if v != held {
                        self.goal.insert(c, v);
                        self.queue.push((self.now + u64::from(delay), c, v));
                    }
                }
                Part::Sink => {
                    let new = FACES.iter().map(|&f| self.seen_from(add(c, f), c)).max();
                    let (old, new) = (self.sink[&c], new.unwrap_or(0));
                    if old != new {
                        changes.push(Change { cell: c, old, new });
                    }
                }
                _ => {}
            }
        }
        for c in &changes {
            self.sink.insert(c.cell, c.new);
        }
        self.now += 1;
        changes
    }

    pub fn level(&self, c: Cell) -> u8 {
        match self.parts.get(&c) {
            None => 0,
            Some(Part::Wire { .. }) => self.net(c),
            Some(Part::Sink) => self.sink[&c],
            Some(_) => self.out[&c],
        }
    }
}
