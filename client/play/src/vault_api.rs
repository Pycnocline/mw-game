//! 游戏会话对外的库网终端入口：界面按终端位置查看、存入、取出。
//!
//! 物品名取自游戏自己的物品表，调用方不用同时借用两个部分。

use crate::game::VoxelGame;
use mw_vault::media::Medium;
use mw_vault::terminal::{Denied, Entry, Terminal};
use mw_vault::Key;
use mw_world::BlockPos;

impl VoxelGame {
    /// 终端上看到的条目。终端不在线时为 `None`。
    pub fn vault_entries(&mut self, term: BlockPos, view: &Terminal) -> Option<Vec<Entry>> {
        self.vault.entries(term, view, self.industry.items())
    }

    /// 存入终端所在的网络，返回存入量，装不下的留在手上。
    pub fn vault_put(
        &mut self,
        term: BlockPos,
        medium: Medium,
        key: Key,
        n: u64,
    ) -> Option<Result<u64, Denied>> {
        self.vault.put(term, medium, key, n)
    }

    /// 从网络取出至多 `n`，不超过 `limit`。
    pub fn vault_take(
        &mut self,
        term: BlockPos,
        medium: Medium,
        key: Key,
        n: u64,
        limit: u64,
    ) -> Option<Result<u64, Denied>> {
        self.vault.take(term, medium, key, n, limit)
    }
}
