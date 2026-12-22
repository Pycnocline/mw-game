//! 找路：在方块格上搜一条能走、能跳、必要时挖穿或垫一块的路。只算路，不动身子。

use crate::bot::Bot;
use crate::sense::SIDES;
use crate::walk::FILLER;
use glam::Vec3;
use mw_world::{BlockId, BlockPos, BlockRegistry};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

/// 一次找路最多展开几格。
const MOST_NODES: usize = 40_000;
/// 走一格的秒数。
const PACE: f32 = 0.2;
/// 估价放大几倍：路不一定最短，但搜得快得多。
const HASTE: f32 = 2.0;

/// 一格对走路的人意味着什么。
#[derive(Clone, Copy, Debug, PartialEq)]
enum Cell {
    Open,
    Water,
    /// 挖开要几秒。
    Rock(f32),
    Never,
}

/// 路上的一步。
#[derive(Clone, Copy, Debug)]
pub(crate) struct Step {
    /// 走到哪一格。
    pub to: BlockPos,
    /// 走之前要在这里垫一块。
    pub fill: Option<BlockPos>,
}

type Key = (i32, i32, i32);
/// 每格的最省用时，和从哪一格怎么来的。
type Trail = HashMap<Key, (f32, Option<(Key, Step)>)>;

fn key(p: BlockPos) -> Key {
    (p.x, p.y, p.z)
}

/// 方块中心。
pub fn mid(p: BlockPos) -> Vec3 {
    Vec3::new(p.x as f32 + 0.5, p.y as f32 + 0.5, p.z as f32 + 0.5)
}

struct Map<'a> {
    bot: &'a Bot,
    cost: std::cell::RefCell<HashMap<BlockId, Cell>>,
    filler: u32,
}

impl Map<'_> {
    fn cell(&self, p: BlockPos) -> Cell {
        let Some(id) = self.bot.game.block(p) else {
            return Cell::Never;
        };
        if self.bot.mine.contains(&[p.x, p.y, p.z]) {
            return Cell::Never;
        }
        *self.cost.borrow_mut().entry(id).or_insert_with(|| {
            let reg = self.bot.game.registry();
            let Some(def) = reg.def(id) else {
                return Cell::Never;
            };
            if def.liquid {
                return if def.name.contains("water") {
                    Cell::Water
                } else {
                    Cell::Never
                };
            }
            if !def.solid && reg.submerged_in(id).is_some() {
                return Cell::Water;
            }
            if !def.solid {
                return if def.name.contains("fire") {
                    Cell::Never
                } else {
                    Cell::Open
                };
            }
            self.bot.break_secs(id).map_or(Cell::Never, Cell::Rock)
        })
    }

    /// 站得住：脚下是实心，或人泡在水里。
    fn holds(&self, p: BlockPos) -> bool {
        let below = p.offset([0, -1, 0]);
        self.solid(below) || self.cell(p) == Cell::Water
    }

    fn solid(&self, p: BlockPos) -> bool {
        self.bot
            .game
            .block(p)
            .is_some_and(|b| self.bot.game.registry().is_solid(b))
    }

    /// 让这一格空出来要花的秒数。挖开会放出水的加价，会放出岩浆的不挖。
    fn clear(&self, p: BlockPos) -> Option<f32> {
        match self.cell(p) {
            Cell::Open => Some(0.0),
            Cell::Water => Some(1.2),
            Cell::Never => None,
            Cell::Rock(secs) => {
                let mut extra = 0.3;
                for d in SIDES.iter().filter(|d| d[1] >= 0) {
                    let q = p.offset(*d);
                    match self.cell(q) {
                        Cell::Water => extra += 6.0,
                        Cell::Never if !self.solid(q) => return None,
                        _ => {}
                    }
                }
                Some(secs + extra)
            }
        }
    }

    /// 要踩的那块，前几步开路时会不会先被自己挖掉。来回折着往上爬最容易这样踩空。
    fn undermined(&self, best: &Trail, mut k: Key, to: BlockPos) -> bool {
        let under = to.offset([0, -1, 0]);
        if !self.solid(under) {
            return false;
        }
        let mut above = to.y;
        for _ in 0..12 {
            // 身子占两格，往上跳时头顶再多清一格。
            let tall = if above > k.1 { 2 } else { 1 };
            if (k.0, k.2) == (under.x, under.z) && (k.1..=k.1 + tall).contains(&under.y) {
                return true;
            }
            above = k.1;
            let Some((from, _)) = best.get(&k).and_then(|b| b.1) else {
                return false;
            };
            k = from;
        }
        false
    }

    fn steps(&self, p: BlockPos, out: &mut Vec<(Step, f32)>) {
        let up = |q: BlockPos, n: i32| q.offset([0, n, 0]);
        let walk = |to: BlockPos| Step { to, fill: None };
        for d in [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]] {
            let n = p.offset(d);
            let Some(mut head) = self.clear(up(n, 1)) else {
                continue;
            };
            if self.cell(up(n, 1)) == Cell::Water {
                head += 6.0;
            }
            if let Some(feet) = self.clear(n) {
                if self.holds(n) {
                    out.push((walk(n), PACE + head + feet));
                } else {
                    for k in 1..=3 {
                        let q = up(n, -k);
                        if self.cell(q) != Cell::Open && self.cell(q) != Cell::Water {
                            break;
                        }
                        if self.holds(q) {
                            out.push((walk(q), PACE + 0.15 * k as f32 + head + feet));
                            break;
                        }
                    }
                    if self.filler > 0 && self.solid(up(p, -1)) {
                        out.push((
                            Step {
                                to: n,
                                fill: Some(up(n, -1)),
                            },
                            2.5 + head + feet,
                        ));
                    }
                }
            }
            if self.solid(n) && self.holds(p) {
                if let (Some(a), Some(b)) = (self.clear(up(p, 2)), self.clear(up(n, 2))) {
                    out.push((walk(up(n, 1)), 0.45 + a + b + head));
                }
            }
        }
        let below = up(p, -1);
        if let Some(c) = self.clear(below) {
            // 不往水底扎，免得憋死。
            let dive = self.cell(p) == Cell::Water && self.cell(below) == Cell::Water;
            if !dive && (self.solid(up(p, -2)) || self.cell(below) == Cell::Water) {
                out.push((walk(below), 0.4 + c));
            }
        }
        if let Some(c) = self.clear(up(p, 2)) {
            if self.cell(p) == Cell::Water {
                // 人浮不出水面，只在水里往上游。
                if self.cell(up(p, 1)) == Cell::Water {
                    out.push((walk(up(p, 1)), 0.5 + c));
                }
            } else if self.filler > 0 && self.solid(below) {
                out.push((
                    Step {
                        to: up(p, 1),
                        fill: Some(p),
                    },
                    1.5 + c,
                ));
            }
        }
    }
}

impl Bot {
    /// 搜一条路；够不着时给一条通到最近处的路，一步都走不了为 `None`。
    pub(crate) fn route(
        &self,
        aim: Vec3,
        there: &dyn Fn(&Bot, BlockPos) -> bool,
    ) -> Option<Vec<Step>> {
        let map = Map {
            bot: self,
            cost: Default::default(),
            filler: FILLER.iter().map(|k| self.free(k)).sum(),
        };
        let start = self.cell();
        let guess = |p: BlockPos| (mid(p) - aim).length() * PACE * HASTE;
        let mut best: Trail = HashMap::from([(key(start), (0.0, None))]);
        let mut open = BinaryHeap::from([(Reverse((guess(start) * 1000.0) as u32), key(start))]);
        let mut done = std::collections::HashSet::new();
        let mut near = (f32::INFINITY, key(start));
        // 徒手挖石头很慢，按上面那笔账会觉得原地最好；那时只看谁离得近。
        let mut close = near;
        let mut next = Vec::new();
        let mut end = None;
        while let Some((_, k)) = open.pop() {
            if !done.insert(k) {
                continue;
            }
            let p = BlockPos::new(k.0, k.1, k.2);
            if there(self, p) {
                end = Some(k);
                break;
            }
            let g = best[&k].0;
            if guess(p) + g * 0.05 < near.0 {
                near = (guess(p) + g * 0.05, k);
            }
            if guess(p) < close.0 {
                close = (guess(p), k);
            }
            if done.len() > MOST_NODES {
                break;
            }
            next.clear();
            map.steps(p, &mut next);
            for (s, c) in &next {
                let sore = self.sore.get(&[s.to.x, s.to.y, s.to.z]).copied();
                let (q, g) = (key(s.to), g + c + 6.0 * sore.unwrap_or(0) as f32);
                if s.fill.is_none() && map.undermined(&best, k, s.to) {
                    continue;
                }
                if best.get(&q).is_none_or(|b| g < b.0) {
                    best.insert(q, (g, Some((k, *s))));
                    open.push((Reverse(((g + guess(s.to)) * 1000.0) as u32), q));
                }
            }
        }
        // 太远或还没载入：先走到搜到的最近处，到了再搜。
        let part = if near.1 == key(start) { close } else { near };
        let mut at = end.unwrap_or(part.1);
        let mut path = Vec::new();
        while let Some((from, s)) = best[&at].1 {
            path.push(s);
            at = from;
        }
        path.reverse();
        (!path.is_empty()).then_some(path)
    }
}
