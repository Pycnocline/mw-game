//! 提交：把差量交给宿主存储并推进区块修订。

use crate::{chunk_of, BlockPos, TerrainStage, TerrainWrite};
use mw_world::BlockId;
use std::collections::BTreeMap;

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
    revs: BTreeMap<[i32; 3], u64>,
    pending: Vec<BlockChange>,
}

impl TerrainState {
    /// 区块修订，从未被提交触及的区块为 0。
    pub fn rev(&self, chunk: [i32; 3]) -> u64 {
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
) -> Vec<[i32; 3]> {
    let mut touched = Vec::new();
    for (pos, block) in stage.iter() {
        host.set(pos, block);
        state.pending.push(BlockChange {
            pos,
            block,
            at_ms: now_ms,
        });
        touched.push(chunk_of(pos));
    }
    state.placements = state.placements.saturating_add(stage.len() as u64);
    touched.sort_unstable();
    touched.dedup();
    for chunk in &touched {
        let rev = state.revs.entry(*chunk).or_insert(0);
        *rev = rev.saturating_add(1);
    }
    touched
}
