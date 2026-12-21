//! 附近查找：查找物品（16 格内的容器与设备，联网存储走授权终端，高亮 5 秒）与按名称查找方块。

use super::{dist2, Pos};
use crate::item::ItemId;

/// 附近查找物品的半径，格。
pub const FIND_RADIUS: u32 = 16;
/// 高亮持续的游戏毫秒（5 秒）。
pub const HIGHLIGHT_MS: u64 = 5_000;
/// 附近查找物品的默认按键。
pub const FIND_KEY: char = 'Y';

/// 附近的一个容器或设备及其内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Holder {
    /// 位置。
    pub pos: Pos,
    /// 里面有的物品。
    pub items: Vec<ItemId>,
    /// 是否属于联网存储（需经授权终端）。
    pub networked: bool,
}

/// 查找物品：返回半径内含 `wanted` 的容器位置，按位置排序。联网存储的容器只有
/// `terminal_authorized` 为真时才计入。
pub fn find_item(
    origin: Pos,
    holders: &[Holder],
    wanted: ItemId,
    terminal_authorized: bool,
) -> Vec<Pos> {
    let r2 = u64::from(FIND_RADIUS).pow(2);
    let mut out: Vec<Pos> = holders
        .iter()
        .filter(|h| dist2(origin, h.pos) <= r2)
        .filter(|h| terminal_authorized || !h.networked)
        .filter(|h| h.items.contains(&wanted))
        .map(|h| h.pos)
        .collect();
    out.sort();
    out
}

/// 按方块名称在半径内查找：名称包含 `query`（忽略大小写、去首尾空白，空查询无结果）的方块位置，
/// 半径由调用方给出（含边界），结果按位置排序。
pub fn find_block(origin: Pos, radius: u32, blocks: &[(Pos, &str)], query: &str) -> Vec<Pos> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let r2 = u64::from(radius).pow(2);
    let mut out: Vec<Pos> = blocks
        .iter()
        .filter(|(p, name)| dist2(origin, *p) <= r2 && name.to_lowercase().contains(&q))
        .map(|(p, _)| *p)
        .collect();
    out.sort();
    out
}

/// 一次高亮：从 `start_ms` 起持续 [`HIGHLIGHT_MS`]。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Highlight {
    start_ms: u64,
}

impl Highlight {
    /// 在游戏时间 `now_ms` 开始高亮。
    pub fn start(now_ms: u64) -> Self {
        Self { start_ms: now_ms }
    }

    /// 游戏时间 `now_ms` 时是否仍在高亮。
    pub fn active(&self, now_ms: u64) -> bool {
        now_ms >= self.start_ms && now_ms - self.start_ms < HIGHLIGHT_MS
    }
}
