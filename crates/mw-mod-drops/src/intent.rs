//! 掉落物域的意图与计划：纯数据，不含时钟与随机数。

use mw_runtime::action::ResKey;

/// 编排层生成的意图。位置单位米，延迟单位毫秒。
#[derive(Clone, Debug, PartialEq)]
pub enum Intent {
    /// 生成一堆，件数不得超过该物品的堆叠上限。
    Spawn {
        /// 位置。
        pos: [f32; 3],
        /// 初速，米每秒。
        vel: [f32; 3],
        /// 物品键，含完整附加数据。
        key: ResKey,
        /// 件数，至少 1。
        count: u32,
        /// 拾取冷却，毫秒。
        delay_ms: u32,
    },
    /// 按堆叠上限拆成几堆撒落，各堆方向由编号决定。
    Scatter {
        /// 位置。
        pos: [f32; 3],
        /// 物品键，含完整附加数据。
        key: ResKey,
        /// 总件数，至少 1。
        count: u32,
        /// 拾取冷却，毫秒。
        delay_ms: u32,
    },
    /// 按编号取走一堆里的至多 `max` 件。距离与背包容量由编排层核对，这里只看这一堆。
    Take {
        /// 掉落物编号。
        id: u64,
        /// 最多取多少件，至少 1。
        max: u32,
        /// 请求读到的域修订，不符则 `Stale`；`None` 不核对。
        expect: Option<u64>,
    },
}

/// 域内计划，纯数据。
#[derive(Clone, Debug, PartialEq)]
pub enum Plan {
    /// 生成或撒落。`piles` 是会产生的堆数。
    Spawn {
        /// 位置。
        pos: [f32; 3],
        /// 初速，撒落时忽略。
        vel: [f32; 3],
        /// 物品键。
        key: ResKey,
        /// 总件数。
        count: u32,
        /// 拾取冷却，毫秒。
        delay_ms: u32,
        /// 是否撒落。
        scatter: bool,
        /// 产生的堆数。
        piles: u32,
    },
    /// 取走一堆里的 `count` 件，`key` 是核对时这一堆的物品键。
    Take {
        /// 掉落物编号。
        id: u64,
        /// 物品键。
        key: ResKey,
        /// 取走件数。
        count: u32,
    },
}
