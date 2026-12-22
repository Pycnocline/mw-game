//! 分层排版：离目标越远的工序越靠左，跨层的连线在中间列占一个窄位绕过卡片。

use mw_items::flow::Graph;

use crate::draw::Rect;

pub(crate) const CARD_W: f32 = 156.0;
pub(crate) const CARD_H: f32 = 60.0;
const GUTTER: f32 = 46.0;
const ROW_GAP: f32 = 10.0;
/// 过路连线占的高度。
const PASS_H: f32 = 8.0;

pub(crate) struct Wire {
    /// 产出方与使用方的节点编号。
    pub from: usize,
    pub to: usize,
    /// 横平竖直的折线。
    pub points: Vec<(f32, f32)>,
}

pub(crate) struct Layout {
    /// 看得见的节点和它的卡片。
    pub cards: Vec<(usize, Rect)>,
    pub wires: Vec<Wire>,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone)]
struct Item {
    node: Option<usize>,
    /// 右边一列里和它相连的位置。
    right: Vec<usize>,
    left: Vec<usize>,
    y: f32,
}

impl Item {
    fn new(node: Option<usize>) -> Self {
        Self {
            node,
            right: Vec::new(),
            left: Vec::new(),
            y: 0.0,
        }
    }

    fn height(&self) -> f32 {
        if self.node.is_some() {
            CARD_H
        } else {
            PASS_H
        }
    }

    fn mid(&self) -> f32 {
        self.y + self.height() / 2.0
    }
}

pub(crate) fn layout(graph: &Graph, expanded: &[bool]) -> Layout {
    let n = graph.nodes.len();
    // 目标到每个节点的最长路径就是它的列。
    let mut layer: Vec<Option<usize>> = vec![None; n];
    layer[0] = Some(0);
    for &i in &graph.order {
        let Some(at) = layer[i] else { continue };
        if !expanded[i] {
            continue;
        }
        for e in graph.nodes[i].inputs.iter().filter(|e| !e.back) {
            layer[e.from] = Some(layer[e.from].unwrap_or(0).max(at + 1));
        }
    }
    let deepest = layer.iter().flatten().copied().max().unwrap_or(0);
    let mut columns: Vec<Vec<Item>> = vec![Vec::new(); deepest + 1];
    let mut place = vec![(0, 0); n];
    for &i in &graph.order {
        if let Some(l) = layer[i] {
            let col = deepest - l;
            place[i] = (col, columns[col].len());
            columns[col].push(Item::new(Some(i)));
        }
    }
    // 每条投料线拆成相邻列之间的小段。
    let mut chains: Vec<Chain> = Vec::new();
    for &to in &graph.order {
        if layer[to].is_none() || !expanded[to] {
            continue;
        }
        for e in graph.nodes[to].inputs.iter().filter(|e| !e.back) {
            let (start, end) = (place[e.from], place[to]);
            let mut chain = vec![start];
            for (col, items) in columns.iter_mut().enumerate().take(end.0).skip(start.0 + 1) {
                chain.push((col, items.len()));
                items.push(Item::new(None));
            }
            chain.push(end);
            for pair in chain.windows(2) {
                let ((c, a), (_, b)) = (pair[0], pair[1]);
                columns[c][a].right.push(b);
                columns[c + 1][b].left.push(a);
            }
            chains.push((e.from, to, chain));
        }
    }
    let order = sort_columns(&columns);
    place_rows(&mut columns, &order);
    assemble(&columns, &chains)
}

/// 按相邻列的平均位置反复排序，减少连线交叉。返回每列从上到下的序号。
fn sort_columns(columns: &[Vec<Item>]) -> Vec<Vec<usize>> {
    let mut order: Vec<Vec<usize>> = columns.iter().map(|c| (0..c.len()).collect()).collect();
    let cols = columns.len();
    for sweep in 0..6 {
        let leftwards = sweep % 2 == 0;
        for step in 1..cols {
            let col = if leftwards { cols - 1 - step } else { step };
            let other = if leftwards { col + 1 } else { col - 1 };
            let mut rank = vec![0.0; columns[other].len()];
            for (r, &i) in order[other].iter().enumerate() {
                rank[i] = r as f32;
            }
            let key = |i: usize, now: usize| {
                let item = &columns[col][i];
                let near = if leftwards { &item.right } else { &item.left };
                if near.is_empty() {
                    return now as f32;
                }
                near.iter().map(|&j| rank[j]).sum::<f32>() / near.len() as f32
            };
            let mut keyed: Vec<(f32, usize)> = order[col]
                .iter()
                .enumerate()
                .map(|(now, &i)| (key(i, now), i))
                .collect();
            keyed.sort_by(|a, b| a.0.total_cmp(&b.0));
            order[col] = keyed.into_iter().map(|k| k.1).collect();
        }
    }
    order
}

/// 从目标那一列往左，尽量让每张卡对齐用它的那几张卡。
fn place_rows(columns: &mut [Vec<Item>], order: &[Vec<usize>]) {
    for col in (0..columns.len()).rev() {
        let mut bottom = f32::MIN;
        let mut drift = 0.0;
        let mut linked = 0;
        for &i in &order[col] {
            let item = &columns[col][i];
            let want = (!item.right.is_empty()).then(|| {
                let sum: f32 = item.right.iter().map(|&j| columns[col + 1][j].mid()).sum();
                sum / item.right.len() as f32
            });
            let h = item.height();
            let floor = if bottom == f32::MIN {
                None
            } else {
                Some(bottom + ROW_GAP)
            };
            let y = match (want, floor) {
                (Some(w), Some(f)) => (w - h / 2.0).max(f),
                (Some(w), None) => w - h / 2.0,
                (None, Some(f)) => f,
                (None, None) => 0.0,
            };
            if let Some(w) = want {
                drift += w - (y + h / 2.0);
                linked += 1;
            }
            columns[col][i].y = y;
            bottom = y + h;
        }
        if linked > 0 {
            let shift = drift / linked as f32;
            columns[col].iter_mut().for_each(|it| it.y += shift);
        }
    }
}

/// 一条投料线：（产出节点，使用节点，经过的（列，行））。
type Chain = (usize, usize, Vec<(usize, usize)>);

fn assemble(columns: &[Vec<Item>], chains: &[Chain]) -> Layout {
    let top = columns
        .iter()
        .flatten()
        .map(|i| i.y)
        .fold(f32::MAX, f32::min);
    let x_of = |col: usize| col as f32 * (CARD_W + GUTTER);
    let rect = |(col, i): (usize, usize)| {
        let item = &columns[col][i];
        Rect::new(x_of(col), item.y - top, CARD_W, item.height())
    };
    let mut cards = Vec::new();
    let mut height: f32 = 0.0;
    for (col, items) in columns.iter().enumerate() {
        for (i, item) in items.iter().enumerate() {
            let r = rect((col, i));
            height = height.max(r.bottom());
            if let Some(node) = item.node {
                cards.push((node, r));
            }
        }
    }
    // 进同一张卡的线按来源高低分开接口。
    let port = |to: usize, chain: &Chain| {
        let mine = rect(chain.2[chain.2.len() - 2]).y;
        let all: Vec<f32> = chains
            .iter()
            .filter(|c| c.1 == to)
            .map(|c| rect(c.2[c.2.len() - 2]).y)
            .collect();
        let above = all.iter().filter(|&&y| y < mine).count();
        let end = rect(chain.2[chain.2.len() - 1]);
        end.y + end.h * (above + 1) as f32 / (all.len() + 1) as f32
    };
    let wires = chains
        .iter()
        .map(|chain| {
            let (from, to, path) = chain;
            let first = rect(path[0]);
            let mut at = (first.right(), first.y + first.h / 2.0);
            let mut points = vec![at];
            // 同一列出来的竖线按行错开，看得出谁连谁。
            let lane = (path[0].1 % 7) as f32 * 6.0 - 18.0;
            for (k, &step) in path.iter().enumerate().skip(1) {
                let next = rect(step);
                let last = k + 1 == path.len();
                let y = if last {
                    port(*to, chain)
                } else {
                    next.y + next.h / 2.0
                };
                let bend = next.x - GUTTER / 2.0 + lane;
                at = (next.x, y);
                points.extend([(bend, points[points.len() - 1].1), (bend, y), at]);
                if !last {
                    at = (next.right(), y);
                    points.push(at);
                }
            }
            Wire {
                from: *from,
                to: *to,
                points,
            }
        })
        .collect();
    Layout {
        cards,
        wires,
        width: x_of(columns.len()) - GUTTER,
        height,
    }
}
