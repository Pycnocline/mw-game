//! 提交：把差量交给宿主存储并推进区块修订。

use crate::{chunk_of, BlockPos, TerrainStage, TerrainWrite};
use mw_world::BlockId;
use mw_world::Coord;
use std::collections::BTreeMap;

/// 一次提交的格数达到这么多时按区块成批写入。
const BULK_FROM: usize = 256;

/// 一格被改写的记录，进入待发队列，由系统在下个 `tick` 转成事件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockChange {
    /// 位置。
    pub pos: BlockPos,
    /// 新方块。
    pub block: BlockId,
    /// 提交时的游戏毫秒。
    pub at_ms: u64,
}

/// 随域状态存放的计数：放置次数、区块修订与待发变更。
///
/// 区块修订只在内存里，不入 v1 编码。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TerrainState {
    /// 累计写入的格数。
    pub placements: u64,
    revs: BTreeMap<[Coord; 3], u64>,
    pending: Vec<BlockChange>,
}

impl TerrainState {
    /// 区块修订，从未被提交触及的区块为 0。
    pub fn rev(&self, chunk: [Coord; 3]) -> u64 {
        self.revs.get(&chunk).copied().unwrap_or(0)
    }

    /// 取走待发变更，按提交顺序。
    pub fn take_changes(&mut self) -> Vec<BlockChange> {
        std::mem::take(&mut self.pending)
    }
}

/// 提交差量，返回被触及的区块（升序、去重）。
///
/// 对已核对的修订不可失败：计数饱和累加，写入由宿主存储完成。
/// 每个被触及的区块修订只加一，与写了几格无关。
pub fn commit<W: TerrainWrite + ?Sized>(
    host: &mut W,
    state: &mut TerrainState,
    stage: &TerrainStage,
    now_ms: u64,
) -> Vec<[Coord; 3]> {
    // 少量写入保持按位置的次序；成片改动按区块写，区块之间仍按坐标升序。
    let mut chunks: BTreeMap<[Coord; 3], Vec<(BlockPos, BlockId)>> = BTreeMap::new();
    let bulk = stage.len() >= BULK_FROM;
    for (pos, block) in stage.iter() {
        if !bulk {
            host.set(pos, block);
        }
        chunks.entry(chunk_of(pos)).or_default().push((pos, block));
        state.pending.push(BlockChange {
            pos,
            block,
            at_ms: now_ms,
        });
    }
    if bulk {
        for (chunk, sets) in &chunks {
            host.set_many(*chunk, sets);
        }
    }
    state.placements = state.placements.saturating_add(stage.len() as u64);
    let touched: Vec<[Coord; 3]> = chunks.into_keys().collect();
    for chunk in &touched {
        let rev = state.revs.entry(*chunk).or_insert(0);
        *rev = rev.saturating_add(1);
    }
    touched
}
