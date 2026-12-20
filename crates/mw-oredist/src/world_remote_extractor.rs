//! 萃取塔内容组（`world-remote-extractor`）：能级与外壳、出块节拍、定向介质按批消耗，
//! 以及每批的成分轮次。
//!
//! 出块数只由累计游戏时间决定，因此分多次推进与一次推进结果一致。
//! 成分权重沿用 [`crate::extractor::round`]（只计完整勘测的类型，介质只加强已有成分）。
//! 全部整数运算。

use crate::extractor::{blocks_by, round, DepKind};
use crate::Part;

/// 每消耗 1 份介质对应的块数。
pub const BLOCKS_PER_MEDIUM: u64 = 10;
/// 定向介质给选定成分增加的权重。
pub const MEDIUM_WEIGHT: u32 = 5;

/// 外壳方块 id，只有能级 6、7 两档。
pub fn casing_block_id(tier: u8) -> Option<&'static str> {
    match tier {
        6 => Some("base:extractor_casing_t6"),
        7 => Some("base:extractor_casing_t7"),
        _ => None,
    }
}

/// 能级 6 每 2000 毫秒出 1 块，能级 7 每 1000 毫秒出 1 块；其他能级不能工作。
pub fn block_interval_ms(tier: u8) -> Option<u64> {
    match tier {
        6 => Some(2000),
        7 => Some(1000),
        _ => None,
    }
}

/// 三种定向介质的物品 id，下标 0、1、2 对应 a、b、c。
pub fn medium_item_id(slot: usize) -> Option<&'static str> {
    [
        "base:item_medium_focus_a",
        "base:item_medium_focus_b",
        "base:item_medium_focus_c",
    ]
    .get(slot)
    .copied()
}

/// 开采 `blocks` 块时整批已结清的介质份数。
pub fn medium_units_for(blocks: u64) -> u64 {
    blocks / BLOCKS_PER_MEDIUM
}

/// 一次推进的结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    /// 本次新出的块数。
    pub blocks: u64,
    /// 本次新增、享受介质加成的块数（一整批 10 块才算）。
    pub boosted: u64,
    /// 本次消耗的介质份数。
    pub medium_used: u64,
}

/// 一座萃取塔的出块与介质账。介质每满一批 10 块结清 1 份，用完后继续出块但不再加成。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tower {
    tier: u8,
    medium: u64,
    elapsed_ms: u64,
    blocks: u64,
}

impl Tower {
    /// 以能级和接入的介质份数建塔；非法能级返回 `None`。
    pub fn new(tier: u8, medium: u64) -> Option<Self> {
        block_interval_ms(tier)?;
        Some(Self {
            tier,
            medium,
            elapsed_ms: 0,
            blocks: 0,
        })
    }

    /// 累计已开采块数。
    pub fn blocks(&self) -> u64 {
        self.blocks
    }

    /// 累计已消耗介质份数。
    pub fn medium_used(&self) -> u64 {
        self.used_at(self.blocks)
    }

    /// 剩余介质份数。
    pub fn medium_left(&self) -> u64 {
        self.medium - self.medium_used()
    }

    fn used_at(&self, blocks: u64) -> u64 {
        medium_units_for(blocks).min(self.medium)
    }

    /// 推进 `dt_ms` 毫秒游戏时间。
    pub fn advance(&mut self, dt_ms: u64) -> Step {
        self.elapsed_ms = self.elapsed_ms.saturating_add(dt_ms);
        let total = blocks_by(self.tier, self.elapsed_ms);
        let (old_used, new_used) = (self.used_at(self.blocks), self.used_at(total));
        let step = Step {
            blocks: total - self.blocks,
            boosted: (new_used - old_used) * BLOCKS_PER_MEDIUM,
            medium_used: new_used - old_used,
        };
        self.blocks = total;
        step
    }
}

/// 一批的成分权重：`focus` 为选定成分，且本批有介质时该成分权重加 [`MEDIUM_WEIGHT`]。
/// 未完整勘测的类型不参与。
pub fn batch_weights(
    kinds: &[DepKind],
    full_comp: &[bool],
    focus: Option<&str>,
    has_medium: bool,
) -> Vec<Part> {
    round(kinds, full_comp, focus.filter(|_| has_medium))
}
