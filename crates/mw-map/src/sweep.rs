//! 待刷新的列：玩家周围方形里内容可能变了、还没重读的那些。
//!
//! 静止且没有世界事件时名单为空，不读任何列。每列最多排一次，先进先出，
//! 所以一列从被标记到重读，最多等整个方形轮一遍。

use mw_coord::{coord, Coord};
use std::collections::VecDeque;

/// 以玩家为中心的方形里的待刷新名单。
#[derive(Clone, Debug)]
pub struct Sweep {
    radius: i32,
    /// 中心列与玩家高度；还没定过位时为 `None`。
    at: Option<((Coord, Coord), i32)>,
    /// 列坐标对边长取余得到格号。方形平移时，移出的列把格子让给移入的列。
    queued: Vec<bool>,
    queue: VecDeque<u32>,
}

impl Sweep {
    /// 半径为 `radius` 的方形，边长 `2 * radius + 1`。
    pub fn new(radius: i32) -> Self {
        let side = (radius * 2 + 1) as usize;
        Self {
            radius,
            at: None,
            queued: vec![false; side * side],
            queue: VecDeque::new(),
        }
    }

    /// 方形的半径。
    pub fn radius(&self) -> i32 {
        self.radius
    }

    /// 上次 [`Self::aim`] 给的玩家高度。
    pub fn near_y(&self) -> i32 {
        self.at.map_or(0, |(_, y)| y)
    }

    /// 上次 [`Self::aim`] 给的中心列；还没定过位时为 `None`。
    pub fn center(&self) -> Option<(Coord, Coord)> {
        self.at.map(|(c, _)| c)
    }

    /// 排着队的列数。
    pub fn pending(&self) -> usize {
        self.queue.len()
    }

    /// 把方形对准 `center`，新进入方形的列排进名单。首次定位时排进整个方形。
    /// 高度变化影响哪些列由数据来源决定，调用方另行标记。
    pub fn aim(&mut self, center: (Coord, Coord), near_y: i32) {
        let old = self.at.replace((center, near_y)).map(|(c, _)| c);
        let r = coord(self.radius);
        let Some(old) = old else {
            return self.mark_all();
        };
        if old == center {
            return;
        }
        let kept = |a: Coord, b: Coord| (a.max(b) - r, a.min(b) + r);
        let (keep_x, keep_z) = (kept(old.0, center.0), kept(old.1, center.1));
        for z in center.1 - r..=center.1 + r {
            let row_kept = (keep_z.0..=keep_z.1).contains(&z);
            for x in center.0 - r..=center.0 + r {
                if !row_kept || !(keep_x.0..=keep_x.1).contains(&x) {
                    self.mark(x, z);
                }
            }
        }
    }

    /// 整个方形重新读一遍。
    pub fn mark_all(&mut self) {
        if let Some((c, _)) = self.at {
            let r = coord(self.radius);
            self.mark_area((c.0 - r, c.1 - r), (c.0 + r, c.1 + r));
        }
    }

    /// 标记 `min` 到 `max`（两端都含）里落在方形内的列。
    pub fn mark_area(&mut self, min: (Coord, Coord), max: (Coord, Coord)) {
        let Some((c, _)) = self.at else {
            return;
        };
        let r = coord(self.radius);
        for z in min.1.max(c.1 - r)..=max.1.min(c.1 + r) {
            for x in min.0.max(c.0 - r)..=max.0.min(c.0 + r) {
                self.mark(x, z);
            }
        }
    }

    fn side(&self) -> i32 {
        self.radius * 2 + 1
    }

    /// `(x, z)` 必须在方形内。
    fn mark(&mut self, x: Coord, z: Coord) {
        let side = coord(self.side());
        let slot = (z.rem_euclid(side) * side + x.rem_euclid(side)) as usize;
        if !std::mem::replace(&mut self.queued[slot], true) {
            self.queue.push_back(slot as u32);
        }
    }

    /// 取出下一个要重读的列。
    pub(crate) fn next(&mut self) -> Option<(Coord, Coord)> {
        let ((cx, cz), _) = self.at?;
        let slot = self.queue.pop_front()?;
        self.queued[slot as usize] = false;
        let side = coord(self.side());
        let (x, z) = (slot as Coord % side, slot as Coord / side);
        // 方形里对边长同余的列只有一个。
        let back = |lo: Coord, m: Coord| lo + (m - lo).rem_euclid(side);
        Some((
            back(cx - coord(self.radius), x),
            back(cz - coord(self.radius), z),
        ))
    }
}
