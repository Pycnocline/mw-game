//! 生产流程图：把做出目标要经过的工序画成一张图，原料在左、目标在右，
//! 箭头从产物指向下一道工序。可拖动、缩放、逐步展开、换做法。
//! 叠在任何界面之上，只依赖 `mw_items::flow` 的数据接口。

mod draw;
mod events;
mod layout;

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use mw_items::flow::{FlowBook, Graph, Res};
use mw_items::Inventory;

use crate::ui_audio::UiSound;
use layout::Layout;

/// 超过这么多节点时默认只展开靠近目标的几层。
const AUTO_ALL: usize = 24;
/// 默认展开的层数。
const AUTO_DEPTH: u32 = 3;
/// 可选的目标数量。
const COUNTS: [u64; 6] = [1, 4, 16, 64, 256, 1024];
/// 顶栏高度。
const HEADER: f32 = 46.0;

/// 一张打开着的流程图。
pub struct FlowView {
    book: Rc<FlowBook>,
    target: usize,
    count: u64,
    /// 玩家换过的做法。
    choices: HashMap<usize, Option<usize>>,
    /// 和默认展开状态相反的节点（资源编号）。
    toggled: HashSet<usize>,
    /// 全部展开。
    all: bool,
    /// 之前看过的目标。
    back: Vec<usize>,
    size: (f32, f32),
    /// 缩放与平移；`None` 表示下次画时按全图摆放。
    camera: Option<Camera>,
    pointer: (f32, f32),
    drag: Option<(f32, f32)>,
    sounds: Vec<UiSound>,
}

/// 图上坐标到屏幕坐标。
#[derive(Clone, Copy, Debug, PartialEq)]
struct Camera {
    zoom: f32,
    x: f32,
    y: f32,
}

/// 这一刻要画和要点的东西。
struct Scene {
    graph: Graph,
    layout: Layout,
    camera: Camera,
    /// 各节点是否展开。
    expanded: Vec<bool>,
}

impl FlowView {
    /// `target` 没有出现在任何配方里时返回 `None`。
    pub(crate) fn new(book: Rc<FlowBook>, target: &Res, size: (f32, f32)) -> Option<Self> {
        let target = book.id(target)?;
        Some(Self {
            book,
            target,
            count: 1,
            choices: HashMap::new(),
            toggled: HashSet::new(),
            all: false,
            back: Vec::new(),
            size,
            camera: None,
            pointer: (-1.0, -1.0),
            drag: None,
            sounds: Vec::new(),
        })
    }

    /// 取出并清空流程图产生的界面音效事件（待 `ui_lookup.rs` 统一汇总排空）。
    #[allow(dead_code)]
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    fn graph(&self, inv: &Inventory) -> Graph {
        let stock = |r: &Res| match r {
            Res::Item(i) => u64::from(inv.count(*i)),
            Res::Fluid(_) => 0,
        };
        self.book
            .graph(self.target, self.count, &self.choices, &stock)
    }

    /// 各节点是否展开。
    fn expanded(&self, graph: &Graph) -> Vec<bool> {
        let mut depth = vec![u32::MAX; graph.nodes.len()];
        depth[0] = 0;
        for &i in &graph.order {
            for e in &graph.nodes[i].inputs {
                depth[e.from] = depth[e.from].min(depth[i].saturating_add(1));
            }
        }
        let small = graph.nodes.len() <= AUTO_ALL;
        graph
            .nodes
            .iter()
            .zip(depth)
            .map(|(n, d)| self.all || (small || d < AUTO_DEPTH) != self.toggled.contains(&n.res))
            .collect()
    }

    fn scene(&self, inv: &Inventory) -> Scene {
        let graph = self.graph(inv);
        let expanded = self.expanded(&graph);
        let layout = layout::layout(&graph, &expanded);
        let camera = self.camera.unwrap_or_else(|| self.fit(&layout, 0.6));
        Scene {
            graph,
            layout,
            camera,
            expanded,
        }
    }

    /// 全图放得下就居中；放不下时保持看得清的缩放，从最左边的第一步看起。
    fn fit(&self, l: &Layout, least: f32) -> Camera {
        let (w, h) = (self.size.0 - 32.0, self.size.1 - HEADER - 40.0);
        let zoom = (w / l.width).min(h / l.height).clamp(least, 1.4);
        let spare = self.size.0 - l.width * zoom;
        let x = (spare / 2.0).max(16.0);
        let y = HEADER + 8.0 + ((h - l.height * zoom) / 2.0).max(0.0);
        Camera { zoom, x, y }
    }

    fn retarget(&mut self, res: usize) {
        self.target = res;
        self.toggled.clear();
        self.all = false;
        self.camera = None;
    }
}
