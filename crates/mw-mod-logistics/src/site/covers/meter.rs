//! 定量件：每秒一次，对指定的一种物品按模式搬一回。
//!
//! 数量规则在 `MeterMode::plan`。来源和目标的存量取存储自己报的数（箱子会报，机器不报时来源退而用
//! 能取到的件数）；目标存量不知道时，补到与保留不动，只有每次正好能在机器上用，货放不下的会退回来源。

use mw_logistics::logistics_machine_covers::{MeterMode, METER_MAX};
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;

/// 两次动作的间隔（毫秒）。基础组没给，暂取 1 秒。
pub const METER_INTERVAL_MS: u64 = 1_000;

/// 一次定量动作，返回搬走的件数。`src` 是出货一侧。
pub(super) fn act(
    mode: MeterMode,
    item: u32,
    src: &mut dyn ItemStore,
    dst: &mut dyn ItemStore,
) -> u32 {
    let only = |i: u32| i == item;
    let source_have = src
        .held(item)
        .or_else(|| src.peek(&only).map(|s| s.count))
        .unwrap_or(0);
    let target_have = match (mode, dst.held(item)) {
        (MeterMode::Exact(_) | MeterMode::Keep(_), have) => have.unwrap_or(0),
        (MeterMode::TopUp(_), Some(have)) => have,
        (MeterMode::TopUp(_), None) => return 0,
    };
    let n = mode.plan(source_have, target_have, METER_MAX);
    if n == 0 {
        return 0;
    }
    let Some(got) = src.take(n, &only) else {
        return 0;
    };
    let took = dst.give(got);
    if took < got.count {
        src.give(Stack {
            item,
            count: got.count - took,
        });
    }
    // 每次正好：放不下整数件就不算数，全部退回。
    if let MeterMode::Exact(want) = mode {
        if took < want {
            if let Some(back) = dst.take(took, &only) {
                src.give(back);
            }
            return 0;
        }
    }
    took
}
