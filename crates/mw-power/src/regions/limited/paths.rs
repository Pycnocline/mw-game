//! 深树按最大子树拆重链。跨一条轻边，剩余子树大小至少减半。
//! 每次从负载到根只查询或扣减 O(log n) 个连续区间，每区间 O(log n)。
use super::{Grid, Power, Tree, Wait};
use std::ops::Range;

#[derive(Clone, Copy)]
struct Minimum {
    room: Power,
    edge: usize,
}

impl Minimum {
    const EMPTY: Self = Self {
        room: Power::MAX,
        edge: usize::MAX,
    };

    // 链从上游向下游排。余量相同时，较右的边离负载更近。
    fn combine(self, right: Self) -> Self {
        if self.room < right.room {
            self
        } else {
            right
        }
    }
}

pub(super) struct Paths {
    head: Vec<usize>,
    pos: Vec<usize>,
    ranges: Vec<Range<usize>>,
    minimum: Vec<Minimum>,
    pending: Vec<Power>,
}

impl Paths {
    pub fn build(grid: &Grid, tree: &Tree, used: &[Power]) -> Self {
        let nodes = grid.spec().nodes;
        let root = grid.spec().sources[0].port.node;
        // 叶节点先出队。按子树大小挑选重儿子，复用反向队列给重链编号。
        let mut children = vec![0; nodes];
        for i in 0..nodes {
            if let Some((parent, _)) = tree.upstream(i) {
                children[parent] += 1;
            }
        }
        let mut order = (0..nodes).filter(|&i| children[i] == 0).collect::<Vec<_>>();
        let mut heavy = vec![nodes; nodes];
        let mut size = vec![1usize; nodes];
        let mut index = 0;
        while index < order.len() {
            let node = order[index];
            index += 1;
            if let Some((parent, _)) = tree.upstream(node) {
                size[parent] += size[node];
                if heavy[parent] == nodes || size[node] > size[heavy[parent]] {
                    heavy[parent] = node;
                }
                children[parent] -= 1;
                if children[parent] == 0 {
                    order.push(parent);
                }
            }
        }
        debug_assert_eq!(order.last(), Some(&root));
        let mut pos = vec![0; nodes];
        let mut head = vec![nodes; nodes];
        let base = nodes.next_power_of_two();
        let mut minimum = vec![Minimum::EMPTY; base * 2];
        let mut cursor = 0;
        for &first in order.iter().rev() {
            if head[first] != nodes {
                continue;
            }
            let mut node = first;
            while node != nodes {
                head[node] = first;
                pos[node] = cursor;
                if let Some((_, edge)) = tree.upstream(node) {
                    let room = grid.spec().links[edge].capacity - used[edge];
                    minimum[base + cursor] = Minimum { room, edge };
                }
                node = heavy[node];
                cursor += 1;
            }
        }
        for i in (1..base).rev() {
            minimum[i] = minimum[2 * i].combine(minimum[2 * i + 1]);
        }
        Self {
            head,
            pos,
            ranges: Vec::new(),
            minimum,
            pending: vec![0; base],
        }
    }

    fn debit(&mut self, index: usize, amount: Power) {
        self.minimum[index].room -= amount;
        if let Some(pending) = self.pending.get_mut(index) {
            *pending += amount;
        }
    }

    fn push(&mut self, index: usize) {
        let amount = std::mem::take(&mut self.pending[index]);
        if amount != 0 {
            self.debit(2 * index, amount);
            self.debit(2 * index + 1, amount);
        }
    }

    // amount=0 只查询。检查完整条路径能授予一整批后再统一扣减。
    fn visit(
        &mut self,
        i: usize,
        lo: usize,
        hi: usize,
        range: &Range<usize>,
        amount: Power,
    ) -> Minimum {
        if range.start <= lo && hi <= range.end {
            self.debit(i, amount);
            return self.minimum[i];
        }
        self.push(i);
        let mid = (lo + hi) / 2;
        let mut result = Minimum::EMPTY;
        if range.start < mid {
            result = self.visit(i * 2, lo, mid, range, amount);
        }
        if range.end > mid {
            result = result.combine(self.visit(i * 2 + 1, mid, hi, range, amount));
        }
        if amount != 0 {
            self.minimum[i] = self.minimum[2 * i].combine(self.minimum[2 * i + 1]);
        }
        result
    }

    pub fn reserve(&mut self, tree: &Tree, mut node: usize, q: Power, supply: Power) -> Wait {
        self.ranges.clear();
        let mut wait = Wait::SourceShort;
        let mut amount = supply.min(q);
        while amount > 0 {
            let first = self.head[node];
            // 根只占编号 0，无上游边。其余节点的编号代表自身入边。
            let range = self.pos[first].max(1)..self.pos[node] + 1;
            if range.is_empty() {
                break;
            }
            let min = self.visit(1, 0, self.pending.len(), &range, 0);
            if min.room < amount {
                amount = min.room;
                wait = Wait::Link(min.edge);
            }
            self.ranges.push(range);
            let Some((upstream, _)) = tree.upstream(first) else {
                break;
            };
            node = upstream;
        }
        if amount < q {
            return wait;
        }
        while let Some(range) = self.ranges.pop() {
            self.visit(1, 0, self.pending.len(), &range, q);
        }
        Wait::None
    }

    pub fn write(mut self, grid: &Grid, used: &mut [Power]) {
        let base = self.pending.len();
        for i in 1..base {
            self.push(i);
        }
        for &Minimum { room, edge } in &self.minimum[base..] {
            if edge != usize::MAX {
                used[edge] = grid.spec().links[edge].capacity - room;
            }
        }
    }
}
