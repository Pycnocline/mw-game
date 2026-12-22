//! 给一套铸模想一套能灌满的槽：从浇口出发，把离得最近的铸模依次连上，再按规则试浇。

use mw_play::casting::rules::{Bed, Cell, H, LAYOUTS, SPOUT, W};
use std::collections::VecDeque;

/// 要挖开的格。试浇灌不满为 `None`。
pub fn channels(layout: usize) -> Option<Vec<Cell>> {
    let l = &LAYOUTS[layout];
    let mut linked: Vec<Cell> = vec![SPOUT];
    let mut left: Vec<usize> = (0..l.molds.len()).collect();
    let mut dug: Vec<Cell> = Vec::new();
    while !left.is_empty() {
        // 从已连上的格往外一圈圈找，先碰到哪个铸模就接哪个。
        let mut from = vec![None; usize::from(W) * usize::from(H)];
        let at = |c: Cell| usize::from(c.1) * usize::from(W) + usize::from(c.0);
        let mut queue: VecDeque<Cell> = linked.iter().copied().collect();
        for c in &linked {
            from[at(*c)] = Some(*c);
        }
        let mut hit = None;
        while let Some(c) = queue.pop_front() {
            if let Some(m) = l.mold_at(c).filter(|m| left.contains(m)) {
                hit = Some((c, m));
                break;
            }
            for (dx, dy) in [(1i16, 0i16), (0, 1), (0, -1), (-1, 0)] {
                let (x, y) = (i16::from(c.0) + dx, i16::from(c.1) + dy);
                if x < 0 || y < 0 || x >= i16::from(W) || y >= i16::from(H) {
                    continue;
                }
                let n = (x as u8, y as u8);
                if from[at(n)].is_none() {
                    from[at(n)] = Some(c);
                    queue.push_back(n);
                }
            }
        }
        let (mut c, m) = hit?;
        while let Some(p) = from[at(c)].filter(|p| *p != c) {
            if l.mold_at(p).is_none() && p != SPOUT && !linked.contains(&p) {
                dug.push(p);
                linked.push(p);
            }
            c = p;
        }
        for y in 0..H {
            for x in 0..W {
                if l.mold_at((x, y)) == Some(m) {
                    linked.push((x, y));
                }
            }
        }
        left.retain(|i| *i != m);
    }
    let mut bed = Bed::default();
    bed.select(layout);
    bed.tin = crate::sources::good_tin(layout);
    for c in &dug {
        bed.dig(*c, true);
    }
    bed.pour().done().then_some(dug)
}

#[cfg(test)]
mod tests {
    /// 铜钟要两头同时灌，得动脑筋，自动玩家不做；工具和锭两套必须会。
    #[test]
    fn tool_and_ingot_layouts_have_channels_that_fill_them() {
        for (i, l) in mw_play::casting::rules::LAYOUTS.iter().enumerate() {
            if l.key != "bell" {
                assert!(super::channels(i).is_some(), "{} 灌不满", l.key);
            }
        }
    }
}
