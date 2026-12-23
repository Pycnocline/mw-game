//! 按选定的做法展开成图，算出数量和先后。

use std::collections::HashMap;

use super::{FlowBook, Res};

/// 节点之间的投料线，从 `from` 节点流向持有它的节点。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edge {
    /// 来源节点在 `Graph::nodes` 中的下标。
    pub from: usize,
    /// 每做一次要多少。
    pub amount: u64,
    /// 回到了自己的下游：配方成环，这一份不再往下展开。
    pub back: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// 流程图中的一个节点，对应一种资源。
pub struct Node {
    /// 在 [`FlowBook`] 里的资源编号。
    pub res: usize,
    /// 选中的做法；`None` 是直接备料。
    pub way: Option<usize>,
    /// 整张图里需要的总数，含中间产物。
    pub need: u64,
    /// 手头已有的数量，由库存函数给出。
    pub have: u64,
    /// 要做几次。
    pub runs: u64,
    /// 第几步做；备料和不用做的没有。
    pub step: Option<u32>,
    /// 投料线列表，每条指向一个来源节点。
    pub inputs: Vec<Edge>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// 生产流程图：节点列表与拓扑序。
pub struct Graph {
    /// 第一个是目标。
    pub nodes: Vec<Node>,
    /// 拓扑序，目标在前。
    pub order: Vec<usize>,
}

struct Walk<'a> {
    book: &'a FlowBook,
    choices: &'a HashMap<usize, Option<usize>>,
    nodes: Vec<Node>,
    /// 资源编号到（节点，是否已展开完）。
    at: HashMap<usize, (usize, bool)>,
    done: Vec<usize>,
}

impl Walk<'_> {
    fn visit(&mut self, res: usize) -> usize {
        let index = self.nodes.len();
        let way = self
            .choices
            .get(&res)
            .copied()
            .unwrap_or(self.book.default[res])
            .filter(|&w| w < self.book.ways[res].len());
        self.nodes.push(Node {
            res,
            way,
            need: 0,
            have: 0,
            runs: 0,
            step: None,
            inputs: Vec::new(),
        });
        self.at.insert(res, (index, false));
        let inputs = way.map_or(&[][..], |w| &self.book.ways[res][w].inputs[..]);
        for &(input, amount) in inputs {
            let (from, back) = match self.at.get(&input) {
                Some(&(node, finished)) => (node, !finished),
                None => (self.visit(input), false),
            };
            self.nodes[index].inputs.push(Edge { from, amount, back });
        }
        self.at.insert(res, (index, true));
        self.done.push(index);
        index
    }
}

impl FlowBook {
    /// 做 `count` 个 `target` 的流程图。`choices` 覆盖默认做法，`stock` 是手头已有数量
    /// （目标本身不抵扣）。
    pub fn graph(
        &self,
        target: usize,
        count: u64,
        choices: &HashMap<usize, Option<usize>>,
        stock: &dyn Fn(&Res) -> u64,
    ) -> Graph {
        let mut walk = Walk {
            book: self,
            choices,
            nodes: Vec::new(),
            at: HashMap::new(),
            done: Vec::new(),
        };
        walk.visit(target);
        let Walk {
            mut nodes, done, ..
        } = walk;
        // 后序反过来就是拓扑序：目标在前，每个节点排在用到它的节点之后。
        let order: Vec<usize> = done.iter().rev().copied().collect();
        nodes[0].need = count;
        for &i in &order {
            let node = &mut nodes[i];
            node.have = stock(&self.res[node.res]);
            let taken = if i == 0 { 0 } else { node.have.min(node.need) };
            let Some(way) = node.way.map(|w| &self.ways[node.res][w]) else {
                continue;
            };
            node.runs = (node.need - taken).div_ceil(way.out);
            let runs = node.runs;
            for e in node.inputs.clone() {
                if !e.back {
                    nodes[e.from].need = nodes[e.from]
                        .need
                        .saturating_add(runs.saturating_mul(e.amount));
                }
            }
        }
        // 按离目标最远到最近编号，图上从左到右号码递增，而且仍是可行的制作顺序。
        let mut far = vec![0u32; nodes.len()];
        for &i in &order {
            for e in nodes[i].inputs.iter().filter(|e| !e.back) {
                far[e.from] = far[e.from].max(far[i] + 1);
            }
        }
        let mut steps: Vec<usize> = done
            .iter()
            .copied()
            .filter(|&i| nodes[i].runs > 0)
            .collect();
        steps.sort_by_key(|&i| std::cmp::Reverse(far[i]));
        for (n, i) in (1..).zip(steps) {
            nodes[i].step = Some(n);
        }
        Graph { nodes, order }
    }
}
