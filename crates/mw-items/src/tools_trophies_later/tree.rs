//! 成就树：节点状态、箭头颜色、滚动与缩放。

use std::collections::BTreeSet;

/// 节点（与指向它的箭头）的三种状态，对应三种箭头颜色。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeState {
    /// 已完成。
    Done,
    /// 可解锁：前置全部完成但自己还没完成。
    Available,
    /// 未解锁。
    Locked,
}

/// 成就树节点。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeNode {
    /// 成就标识。
    pub id: String,
    /// 前置成就标识；空表示树根。
    pub parents: Vec<String>,
}

/// 一条箭头：从前置指向后继，颜色取后继的状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeArrow {
    /// 前置节点。
    pub from: String,
    /// 后继节点。
    pub to: String,
    /// 箭头颜色对应的状态。
    pub state: NodeState,
}

/// 节点状态：已完成优先；否则前置全部完成（含无前置）为可解锁，其余为未解锁。
pub fn node_state(node: &TreeNode, done: &BTreeSet<String>) -> NodeState {
    if done.contains(&node.id) {
        NodeState::Done
    } else if node.parents.iter().all(|p| done.contains(p)) {
        NodeState::Available
    } else {
        NodeState::Locked
    }
}

/// 全部箭头及其颜色，按节点顺序、再按前置顺序。
pub fn tree_arrows(nodes: &[TreeNode], done: &BTreeSet<String>) -> Vec<TreeArrow> {
    nodes
        .iter()
        .flat_map(|n| {
            let state = node_state(n, done);
            n.parents.iter().map(move |p| TreeArrow {
                from: p.clone(),
                to: n.id.clone(),
                state,
            })
        })
        .collect()
}

/// 成就树的视口：可滚动与缩放。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TreeView {
    /// 滚动偏移 `(x, y)`，夹在 `[0, extent]`。
    pub scroll: (i32, i32),
    /// 缩放，百分数。
    pub zoom: u32,
    extent: (i32, i32),
    zoom_range: (u32, u32),
}

impl TreeView {
    /// 新建视口；可滚动范围与缩放范围由调用方给定，初始缩放 100% 夹进范围。
    pub fn new(extent: (i32, i32), min_zoom: u32, max_zoom: u32) -> Self {
        let (lo, hi) = (min_zoom.min(max_zoom), min_zoom.max(max_zoom));
        Self {
            scroll: (0, 0),
            zoom: 100u32.clamp(lo, hi),
            extent: (extent.0.max(0), extent.1.max(0)),
            zoom_range: (lo, hi),
        }
    }

    /// 滚动，夹在范围内。
    pub fn scroll_by(&mut self, dx: i32, dy: i32) {
        let c =
            |v: i32, d: i32, m: i32| (i64::from(v) + i64::from(d)).clamp(0, i64::from(m)) as i32;
        self.scroll = (
            c(self.scroll.0, dx, self.extent.0),
            c(self.scroll.1, dy, self.extent.1),
        );
    }

    /// 缩放，夹在范围内。
    pub fn set_zoom(&mut self, percent: u32) {
        self.zoom = percent.clamp(self.zoom_range.0, self.zoom_range.1);
    }
}
