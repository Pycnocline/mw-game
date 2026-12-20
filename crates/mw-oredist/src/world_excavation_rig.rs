//! 采掘平台内容组（`world-excavation-rig`）：档位与覆盖、矿体筛选、原矿当量、
//! 钻液按块累计、回填与待回填清单、控制器状态。
//!
//! 逐层计时沿用 [`crate::rig`]；这里只补内容层规则。全部整数运算，只依赖游戏时间。

use crate::rig::{order_cells, Ev, Run};

/// 每块原矿块的当量，微份。
pub const ORE_CHUNK_MICRO: u64 = 330;
/// 平台每开采这么多块消耗 1 份钻液。
pub const BLOCKS_PER_DRILLFLUID: u64 = 20;

/// 平台档位对应的方块 id，只有 2、4、6 三档。
pub fn rig_block_id(tier: u8) -> Option<&'static str> {
    match tier {
        2 => Some("base:rig_t2"),
        4 => Some("base:rig_t4"),
        6 => Some("base:rig_t6"),
        _ => None,
    }
}

/// `blocks` 块原矿块折合的当量，微份。输出口不倍增，交付数量即开采数量。
pub fn ore_micro(blocks: u64) -> u64 {
    blocks.saturating_mul(ORE_CHUNK_MICRO)
}

/// 已开采 `blocks` 块时累计应扣的钻液整份数与不足一份的余块数。
pub fn drillfluid_due(blocks: u64) -> (u64, u64) {
    (
        blocks / BLOCKS_PER_DRILLFLUID,
        blocks % BLOCKS_PER_DRILLFLUID,
    )
}

/// 石粉压成回填料：1 份得 1 块，返回可得回填料数。
pub fn press_backfill(powder: u64) -> u64 {
    powder
}

/// 平台中心 `center`、半径 `radius` 的正方形覆盖内，保留 `ore` 列出的矿体格并升序排列。
/// 非矿体格、覆盖外的格子与重复格都被剔除。
pub fn ore_cells(center: [i64; 2], radius: i64, ore: &[[i64; 2]]) -> Vec<[i64; 2]> {
    let mut cells: Vec<[i64; 2]> = ore
        .iter()
        .copied()
        .filter(|c| (c[0] - center[0]).abs() <= radius && (c[1] - center[1]).abs() <= radius)
        .collect();
    order_cells(&mut cells);
    cells.dedup();
    cells
}

/// 回填头：开启回填后，每采走一格就在原位放 1 块填料，缺料的位置记入待回填清单。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackfillHead {
    enabled: bool,
    stock: u64,
    pending: Vec<[i64; 3]>,
}

impl BackfillHead {
    /// 建立回填头，`stock` 为当前持有的回填料块数。
    pub fn new(enabled: bool, stock: u64) -> Self {
        Self {
            enabled,
            stock,
            pending: vec![],
        }
    }

    /// 某位置被采走。已开启且有料时放填料返回 `true`；缺料记入待回填；未开启什么也不做。
    pub fn on_mined(&mut self, pos: [i64; 3]) -> bool {
        if !self.enabled {
            return false;
        }
        if self.stock > 0 {
            self.stock -= 1;
            return true;
        }
        self.pending.push(pos);
        false
    }

    /// 补入 `n` 块回填料，按记录顺序补放待回填位置，返回本次补放的位置。
    pub fn supply(&mut self, n: u64) -> Vec<[i64; 3]> {
        self.stock = self.stock.saturating_add(n);
        let take = self.stock.min(self.pending.len() as u64) as usize;
        self.stock -= take as u64;
        self.pending.drain(..take).collect()
    }

    /// 待回填清单。
    pub fn pending(&self) -> &[[i64; 3]] {
        &self.pending
    }

    /// 剩余回填料块数。
    pub fn stock(&self) -> u64 {
        self.stock
    }
}

/// 控制器当前阶段。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// 正在下降进入当前层。
    Entering,
    /// 正在逐块采掘当前层。
    Mining,
    /// 所有层已采完，提示“矿体已清空”。
    Cleared,
}

/// 控制器读数：当前层（从 1 起）、阶段与已开采块数。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Status {
    /// 当前层号，已清空时为最后一层。
    pub layer: u32,
    /// 当前阶段。
    pub phase: Phase,
    /// 累计已开采块数。
    pub mined: u64,
}

/// 控制器：保存每层的原始矿体位置，并根据逐层计划读出状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Controller {
    layers: Vec<Vec<[i64; 2]>>,
}

impl Controller {
    /// 记录每层原始矿体位置（各层内部升序）。
    pub fn new(mut layers: Vec<Vec<[i64; 2]>>) -> Self {
        for l in &mut layers {
            order_cells(l);
        }
        Self { layers }
    }

    /// 每层的矿块数，用来建立逐层计划。
    pub fn counts(&self) -> Vec<u32> {
        self.layers.iter().map(|l| l.len() as u32).collect()
    }

    /// 第 `layer` 层（从 1 起）的原始矿体位置。
    pub fn original(&self, layer: u32) -> Option<&[[i64; 2]]> {
        let i = (layer as usize).checked_sub(1)?;
        self.layers.get(i).map(Vec::as_slice)
    }

    /// 由运行中的计划读出当前层与阶段。
    pub fn status(&self, run: &Run) -> Status {
        let (layer, phase) = match run.pending() {
            Some(Ev::Enter(k)) => (k, Phase::Entering),
            Some(Ev::Mined(k, _)) => (k, Phase::Mining),
            None => (self.layers.len() as u32, Phase::Cleared),
        };
        Status {
            layer,
            phase,
            mined: run.mined(),
        }
    }

    /// 是否提示“矿体已清空”。
    pub fn cleared(&self, run: &Run) -> bool {
        self.status(run).phase == Phase::Cleared
    }
}
