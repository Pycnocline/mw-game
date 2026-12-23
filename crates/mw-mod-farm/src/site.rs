//! 地块位置与宿主提供的现场读数。模块不碰世界，灌溉、降雨和气候都经 [`FarmSite`] 输入。
use mw_genome::Climate;
use mw_world::{hash_bits, Coord};

/// 一块地的世界坐标。旧版槽号 `i`（每行 16 格）对应 [`Pos::slot`] 的固定平面。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Pos {
    /// 东西向。
    pub x: Coord,
    /// 高度。
    pub y: Coord,
    /// 南北向。
    pub z: Coord,
}
impl Pos {
    /// 按坐标构造。
    pub const fn new(x: Coord, y: Coord, z: Coord) -> Self {
        Self { x, y, z }
    }
    /// 旧版槽号所在位置：`y = 0` 平面，列为 `i % 16`，行为 `i / 16`。
    pub const fn slot(i: u8) -> Self {
        Self::new((i % 16) as Coord, 0, (i / 16) as Coord)
    }
    /// 旧版槽号平面内的槽号，不在平面内返回 `None`。
    pub fn as_slot(self) -> Option<u8> {
        let ok = self.y == 0 && (0..16).contains(&self.x) && (0..16).contains(&self.z);
        ok.then(|| (self.z * 16 + self.x) as u8)
    }
    /// 杂交取样用的稳定编号。槽号平面沿用槽号，其余位置取坐标的固定混合值。
    pub(crate) fn subject(self) -> u32 {
        self.as_slot().map_or_else(
            || {
                let mix = |h: u32, v: Coord| (h ^ hash_bits(v)).wrapping_mul(0x0100_0193);
                let h = mix(mix(mix(0x811c_9dc5, self.x), self.y), self.z);
                h.max(256)
            },
            u32::from,
        )
    }
    /// 水平四邻，高度相同。
    pub(crate) fn adjacent(self, other: Pos) -> bool {
        self.y == other.y && self.x.abs_diff(other.x) + self.z.abs_diff(other.z) == 1
    }
}

/// 宿主对田地现场的只读回答。所有答案只取决于游戏时间与世界状态，
/// 必须在不同更新频率和线程数下一致。
pub trait FarmSite: Send + Sync + 'static {
    /// 该位置的读数是否已就绪。未就绪（如所在区块尚未读入且没有缓存）的地块暂停成长，
    /// 待就绪后再追赶，不把“还没看到”当成缺水。默认总是就绪。
    fn ready(&self, _pos: Pos) -> bool {
        true
    }
    /// 该位置的基础气候。
    fn climate(&self, pos: Pos) -> Climate;
    /// 从 `at` 毫秒起该位置是否被灌溉，以及该答案持续到的最后一毫秒（含）。
    fn irrigated(&self, pos: Pos, at: u64) -> (bool, u64);
    /// 从 `at` 毫秒起该位置是否淋到足量降雨，以及该答案持续到的最后一毫秒（含）。
    /// 干燥地区和降雪地区不算。
    fn raining(&self, pos: Pos, at: u64) -> (bool, u64);
    /// 该位置是否有足够光照支持植物生长。默认总是透光。
    fn lit(&self, _pos: Pos) -> bool {
        true
    }
    /// 作物从 `at` 毫秒开始第 `stage` 阶段的耗时百分比。默认 100（无随机抖动）。
    fn stage_pacing(&self, _pos: Pos, _stage: u8, _at: u64) -> u32 {
        100
    }
}
