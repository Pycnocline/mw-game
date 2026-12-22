//! 名单已定时直接算出每个电源出多少、每段电缆走多少，不逐份找路。
//!
//! 逐份找路总是先用次序最前的电源，用满或够不着才换下一个，中途还会让先前的电改道。
//! 整张名单走完后，效果就是电源按次序各出尽可能多，与申请先后无关。
//!
//! 每片子树里电源的总出力，与子树用电之差不能超过上游电缆，所以有一个下限和一个上限。
//! 从叶到根查一遍：不到下限就让次序最前的先包下来，超过上限就让次序最后的少出。
//! 走到根时，次序靠前的先出，凑够全部用电为止。每个电源的出力定死后就不再看它，满载的干线再多也不会反复扫。

use super::compact::Compact;
use super::dispatch::Supply;
use super::NONE;
use crate::Power;

/// 一片子树的合计。
#[derive(Clone, Copy, Default)]
struct Sum {
    demand: i64,
    /// 必须出的和最多能出的。
    least: i64,
    most: i64,
}

/// 扣掉各电源的出力，返回每段电缆的流量，送进子树为正。
/// `served` 是每个节点已批准的申请之和，必须能同时供上；否则返回 `None`。
pub(super) fn draw(compact: &Compact, supplies: &mut [Supply], served: &[i64]) -> Option<Vec<i64>> {
    let branches = compact.branches.as_slice();
    let mut sums: Vec<Sum> = (served.iter())
        .map(|&demand| Sum {
            demand,
            ..Sum::default()
        })
        .collect();
    // 每个电源必须出的和最多能出的，按次序排列。
    let mut range: Vec<(i64, i64)> = Vec::with_capacity(supplies.len());
    for s in supplies.iter() {
        range.push((0, s.left as i64));
        sums[s.node].most += s.left as i64;
    }
    let mut first = Heap::new(branches.len(), supplies, false);
    let mut last = Heap::new(branches.len(), supplies, true);
    for at in (0..branches.len()).rev() {
        let b = &branches[at];
        if b.parent == NONE {
            continue;
        }
        let mut sum = sums[at];
        let (low, high) = (sum.demand - b.capacity, sum.demand + b.capacity);
        while sum.least < low {
            let (least, most) = range.get_mut(first.tops[at] as usize)?;
            let more = (low - sum.least).min(*most - *least);
            *least += more;
            sum.least += more;
            if least == most {
                first.pop(at);
            }
        }
        while sum.most > high {
            let (least, most) = range.get_mut(last.tops[at] as usize)?;
            let less = (sum.most - high).min(*most - *least);
            *most -= less;
            sum.most -= less;
            if least == most {
                last.pop(at);
            }
        }
        first.rise(at, b.parent as usize);
        last.rise(at, b.parent as usize);
        let up = &mut sums[b.parent as usize];
        up.demand += sum.demand;
        up.least += sum.least;
        up.most += sum.most;
    }
    let mut flow = served.to_vec();
    for (s, (least, most)) in supplies.iter_mut().zip(range) {
        let sum = &mut sums[compact.roots[branches[s.node].root as usize] as usize];
        let more = (sum.demand - sum.least).clamp(0, most - least);
        sum.least += more;
        s.left -= (least + more) as Power;
        flow[s.node] -= least + more;
    }
    for at in (0..branches.len()).rev() {
        let b = &branches[at];
        if b.parent == NONE {
            if flow[at] != 0 {
                return None;
            }
        } else if flow[at].abs() > b.capacity {
            return None;
        } else {
            flow[b.parent as usize] += flow[at];
        }
    }
    Some(flow)
}

/// 每片子树里还有余地的电源，能取出次序最前或最后的一个。
///
/// 用配对堆：两片子树合并只比较一次，出力已经定死的取出后不再回来。
struct Heap {
    /// 每片子树的堆顶。
    tops: Vec<u32>,
    /// 每个电源的第一个下级，和同一上级的下一个。
    links: Vec<(u32, u32)>,
    /// 取次序最后的，而不是最前的。
    last: bool,
}

impl Heap {
    fn new(nodes: usize, supplies: &[Supply], last: bool) -> Self {
        let mut heap = Self {
            tops: vec![NONE; nodes],
            links: vec![(NONE, NONE); supplies.len()],
            last,
        };
        for (rank, s) in (0..).zip(supplies) {
            heap.tops[s.node] = heap.join(heap.tops[s.node], rank);
        }
        heap
    }

    fn join(&mut self, a: u32, b: u32) -> u32 {
        if a == NONE || b == NONE {
            return a.min(b);
        }
        let (top, under) = if (a < b) != self.last { (a, b) } else { (b, a) };
        self.links[under as usize].1 = self.links[top as usize].0;
        self.links[top as usize].0 = under;
        top
    }

    /// 把一片子树并入它的上游。
    fn rise(&mut self, at: usize, parent: usize) {
        self.tops[parent] = self.join(self.tops[parent], self.tops[at]);
    }

    /// 去掉堆顶。
    fn pop(&mut self, at: usize) {
        let mut rest = self.links[self.tops[at] as usize].0;
        // 先两两合并，再从后往前并成一个。
        let mut pairs = NONE;
        while rest != NONE {
            let a = rest;
            let b = std::mem::replace(&mut self.links[a as usize].1, NONE);
            rest = match b {
                NONE => NONE,
                b => std::mem::replace(&mut self.links[b as usize].1, NONE),
            };
            let pair = self.join(a, b);
            self.links[pair as usize].1 = pairs;
            pairs = pair;
        }
        let mut top = NONE;
        while pairs != NONE {
            let next = std::mem::replace(&mut self.links[pairs as usize].1, NONE);
            top = self.join(top, pairs);
            pairs = next;
        }
        self.tops[at] = top;
    }
}
