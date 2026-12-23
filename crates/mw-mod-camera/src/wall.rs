//! 把相邻的屏拼成电视墙：同一平面、同一朝向、连在一起且放同一个探头的屏合放一幅画面。
//!
//! 朝向按方块状态的 0..=3：前面分别朝北（-z）、东（+x）、南（+z）、西（-x）。画面的“右”是
//! 站在屏前的人的右手边。

use crate::Binding;
use mw_runtime::{coord, delta, Coord};
use std::collections::{BTreeMap, VecDeque};

/// 一面墙横竖最多按这么多格摊画面。
const SPAN: i32 = 32;

/// 世界里的一块屏。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed {
    /// 位置。
    pub pos: [Coord; 3],
    /// 前面朝向 0..=3。
    pub face: u8,
    /// 这块屏自己记的。
    pub binding: Binding,
}

/// 一块屏实际放什么、占整幅画面的哪一格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Panel {
    /// 位置。
    pub pos: [Coord; 3],
    /// 前面朝向 0..=3。
    pub face: u8,
    /// 放哪个位置的探头；没有画面为 `None`。
    pub camera: Option<[Coord; 3]>,
    /// 从左数第几列。
    pub col: u8,
    /// 从上数第几行。
    pub row: u8,
    /// 整幅画面几列。
    pub cols: u8,
    /// 整幅画面几行。
    pub rows: u8,
}

/// 站在屏前看，右手边是哪一步。
pub fn right_of(face: u8) -> [i32; 3] {
    [[-1, 0, 0], [0, 0, -1], [1, 0, 0], [0, 0, 1]][usize::from(face % 4)]
}

fn neighbours(p: &Placed) -> [[Coord; 3]; 4] {
    let r = right_of(p.face);
    let (dx, dz) = (coord(r[0]), coord(r[2]));
    let [x, y, z] = p.pos;
    [
        [x + dx, y, z + dz],
        [x - dx, y, z - dz],
        [x, y + 1, z],
        [x, y - 1, z],
    ]
}

/// 算出每块屏放什么。结果按位置排序，与输入顺序无关。
pub fn layout(screens: &[Placed]) -> Vec<Panel> {
    let at: BTreeMap<[Coord; 3], Placed> = screens.iter().map(|s| (s.pos, *s)).collect();
    let joined = |a: &Placed, pos: [Coord; 3]| at.get(&pos).filter(|b| b.face == a.face).copied();
    // 跟随的屏从最近的点过的屏取画面。
    let mut shown: BTreeMap<[Coord; 3], Binding> = BTreeMap::new();
    let mut queue: VecDeque<Placed> = at
        .values()
        .filter(|s| s.binding != Binding::Follow)
        .copied()
        .collect();
    shown.extend(queue.iter().map(|s| (s.pos, s.binding)));
    while let Some(from) = queue.pop_front() {
        let binding = shown[&from.pos];
        for n in neighbours(&from)
            .into_iter()
            .filter_map(|n| joined(&from, n))
        {
            if let std::collections::btree_map::Entry::Vacant(e) = shown.entry(n.pos) {
                e.insert(binding);
                queue.push_back(n);
            }
        }
    }
    let camera = |pos: &[Coord; 3]| match shown.get(pos) {
        Some(Binding::Camera(c)) => Some(*c),
        _ => None,
    };
    let mut done: BTreeMap<[Coord; 3], Panel> = BTreeMap::new();
    for start in at.values() {
        if done.contains_key(&start.pos) {
            continue;
        }
        let mine = camera(&start.pos);
        let mut group = vec![*start];
        let mut i = 0;
        while i < group.len() {
            let from = group[i];
            i += 1;
            for n in neighbours(&from)
                .into_iter()
                .filter_map(|n| joined(&from, n))
            {
                if camera(&n.pos) == mine && !group.iter().any(|g| g.pos == n.pos) {
                    group.push(n);
                }
            }
        }
        let r = right_of(start.face);
        let along =
            |p: [Coord; 3]| delta(p[0], start.pos[0]) * r[0] + delta(p[2], start.pos[2]) * r[2];
        let (mut left, mut right, mut low, mut high) = (0, 0, start.pos[1], start.pos[1]);
        for g in &group {
            left = left.min(along(g.pos));
            right = right.max(along(g.pos));
            low = low.min(g.pos[1]);
            high = high.max(g.pos[1]);
        }
        let span = |v: i32| v.clamp(0, SPAN - 1) as u8;
        for g in group {
            done.insert(
                g.pos,
                Panel {
                    pos: g.pos,
                    face: g.face,
                    camera: mine,
                    col: span(along(g.pos) - left),
                    row: span(delta(high, g.pos[1])),
                    cols: span(right - left) + 1,
                    rows: span(delta(high, low)) + 1,
                },
            );
        }
    }
    done.into_values().collect()
}

/// 右键一块正放着 `now` 的屏，换成下一个：按位置顺序轮过每个探头，然后关掉。`cameras` 要已排序。
pub fn next_binding(now: Option<[Coord; 3]>, cameras: &[[Coord; 3]]) -> Binding {
    let next = match now {
        Some(c) => cameras.iter().find(|&&p| p > c),
        None => cameras.first(),
    };
    next.map_or(Binding::Off, |&c| Binding::Camera(c))
}
