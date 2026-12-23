//! 脚手架、栈道、栅栏、梯子与走道系列的规则：整列收回、整根收回、自动连接、
//! 护栏单边切换、支索拉线。只处理整数格坐标与集合，不碰渲染与世界存取；
//! 同样输入得到同样结果，与帧率无关。方块登记与世界读写由接线方负责。

use mw_coord::Coord;
use std::collections::BTreeSet;

/// 整数格坐标（x 东、y 上、z 南）。
pub type Pos = (Coord, Coord, Coord);

/// 栅栏高度，单位千分之一格：1.5 格。
pub const FENCE_HEIGHT_MILLI: u32 = 1500;

/// 四个水平方向，自北起顺时针（北为 -z，东为 +x）。
pub const SIDES: [Pos; 4] = [(0, 0, -1), (1, 0, 0), (0, 0, 1), (-1, 0, 0)];

/// 手中工具：空手或扳手。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    /// 空手。
    Bare,
    /// 扳手。
    Wrench,
}

fn up(p: Pos) -> Pos {
    (p.0, p.1 + 1, p.2)
}

fn down(p: Pos) -> Pos {
    (p.0, p.1 - 1, p.2)
}

/// 脚手架能否放在 `at`：必须紧贴在已有脚手架的正上方（从顶部向上连续放置）。
pub fn scaffold_can_place(set: &BTreeSet<Pos>, at: Pos) -> bool {
    !set.contains(&at) && set.contains(&down(at))
}

/// 经过 `at` 的整根竖列（同一 x、z 上连续相邻的格），自下而上。`at` 不在集合里则为空。
pub fn column(set: &BTreeSet<Pos>, at: Pos) -> Vec<Pos> {
    if !set.contains(&at) {
        return Vec::new();
    }
    let mut lo = at;
    while set.contains(&down(lo)) {
        lo = down(lo);
    }
    let mut out = vec![lo];
    while set.contains(&up(*out.last().unwrap())) {
        out.push(up(*out.last().unwrap()));
    }
    out
}

/// 空手挖脚手架：整根收回，返回 `(被移除的格, 返还件数)`。返还只有脚手架本身，每块一件。
pub fn scaffold_dig(set: &mut BTreeSet<Pos>, at: Pos) -> (Vec<Pos>, u32) {
    let cells = column(set, at);
    for c in &cells {
        set.remove(c);
    }
    let n = cells.len() as u32;
    (cells, n)
}

/// 绳梯能否放在 `at`：正上方是支撑方块（`solid`）或已有绳梯，即从上方悬垂。
pub fn rope_ladder_can_place(set: &BTreeSet<Pos>, at: Pos, solid: impl Fn(Pos) -> bool) -> bool {
    !set.contains(&at) && (set.contains(&up(at)) || solid(up(at)))
}

/// 点击绳梯 `at`：只有最下端、且手持空手或扳手才整根收回，返回被收回的格（自下而上）。
pub fn rope_ladder_collect(set: &mut BTreeSet<Pos>, at: Pos, _hand: Hand) -> Vec<Pos> {
    if !set.contains(&at) || set.contains(&down(at)) {
        return Vec::new();
    }
    let cells = column(set, at);
    for c in &cells {
        set.remove(c);
    }
    cells
}

/// 栅栏材质。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FenceKind {
    /// 木栅栏。
    Wood,
    /// 钢栅栏。
    Steel,
}

/// 栅栏是否透视：钢栅栏透视，木栅栏不透视。
pub fn fence_see_through(kind: FenceKind) -> bool {
    kind == FenceKind::Steel
}

/// 栅栏是否挡住起跳：高度 1.5 格，大于 1 格，任何材质都跳不过。
pub fn fence_blocks_jump(jump_height_milli: u32) -> bool {
    jump_height_milli < FENCE_HEIGHT_MILLI
}

/// 栅栏四个方向（北东南西）是否连接：相邻格是栅栏或墙体即连接。
pub fn fence_links(
    at: Pos,
    is_fence: impl Fn(Pos) -> bool,
    is_wall: impl Fn(Pos) -> bool,
) -> [bool; 4] {
    SIDES.map(|d| {
        let n = (at.0 + d.0, at.1, at.2 + d.2);
        is_fence(n) || is_wall(n)
    })
}

/// 走道护栏的状态：被扳手关掉的边（位 0 至 3 对应北东南西）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RailState {
    /// 被关闭的边的位掩码。
    pub off: u8,
}

impl RailState {
    /// 扳手切换某一边（0 至 3）：开变关，关变开。越界的边不处理。
    pub fn toggle(&mut self, side: usize, hand: Hand) {
        if side < 4 && hand == Hand::Wrench {
            self.off ^= 1 << side;
        }
    }

    /// 护栏在四个方向的实际连接：相邻有走道，且该边未被扳手关掉。
    pub fn links(&self, at: Pos, is_catwalk: impl Fn(Pos) -> bool) -> [bool; 4] {
        let mut out = [false; 4];
        for (i, d) in SIDES.iter().enumerate() {
            out[i] = self.off & (1 << i) == 0 && is_catwalk((at.0 + d.0, at.1, at.2 + d.2));
        }
        out
    }
}

/// 走道楼梯 `at` 朝向 `facing`（0 至 3，同 `SIDES`）时连接的上下层走道格：
/// `(下层入口, 上层出口)`。下层在背向一侧同高，上层在朝向一侧高一格。
pub fn stair_ends(at: Pos, facing: usize) -> (Pos, Pos) {
    let d = SIDES[facing % 4];
    (
        (at.0 - d.0, at.1, at.2 - d.2),
        (at.0 + d.0, at.1 + 1, at.2 + d.2),
    )
}

/// 楼梯两端是否都接上走道（`is_catwalk` 判断）。
pub fn stair_connected(at: Pos, facing: usize, is_catwalk: impl Fn(Pos) -> bool) -> bool {
    let (lo, hi) = stair_ends(at, facing);
    is_catwalk(lo) && is_catwalk(hi)
}

/// 支索只能从走道端部放出：起点必须是走道格。
pub fn cable_can_start(start: Pos, is_catwalk: impl Fn(Pos) -> bool) -> bool {
    is_catwalk(start)
}

/// 支索从 `from`（走道端部）斜拉到 `to`（地面）经过的格，含两端，纯整数。
/// 沿最长轴逐格步进，其余两轴按比例取整（向零舍入）。
pub fn cable_path(from: Pos, to: Pos) -> Vec<Pos> {
    let d = (to.0 - from.0, to.1 - from.1, to.2 - from.2);
    let n = d.0.abs().max(d.1.abs()).max(d.2.abs());
    if n == 0 {
        return vec![from];
    }
    (0..=n)
        .map(|i| {
            (
                from.0 + d.0 * i / n,
                from.1 + d.1 * i / n,
                from.2 + d.2 * i / n,
            )
        })
        .collect()
}

/// 栈道板的移速加成（千分比）：不加移速。
pub const BOARDWALK_SPEED_BONUS_PERMILLE: u32 = 0;

/// 栈道板是否贴崖壁放置：身后（`back`）必须是固体。
pub fn boardwalk_can_place(back_solid: bool) -> bool {
    back_solid
}
