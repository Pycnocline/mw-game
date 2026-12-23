//! 服务端区块活跃判定（视野窗口 ∪ 强制加载）、即时停放/唤醒对账与 LRU 游戏时间记录。

use super::AuthorityState;
use mw_world::ChunkPos;

impl AuthorityState {
    /// 当前维度中所有活跃玩家视野窗口的中心区块（确定性升序）。
    pub(in crate::authority) fn active_centers(&self) -> Vec<ChunkPos> {
        let dim = &self.cur_dim;
        self.grants
            .active_centers_in(|id| self.dims.current(id).dim == *dim)
    }

    /// 区块在当前维度是否处于强制加载集合（含 #2774 加载票）。
    pub(in crate::authority) fn is_force_loaded(&self, pos: ChunkPos) -> bool {
        self.force_loaded.contains(&pos) || self.load_tickets.is_protected(pos)
    }

    /// 设置或取消当前维度的强制加载标记（为 #2774 与测试预留），并立即对账停放/唤醒。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn set_force_loaded(&mut self, pos: ChunkPos, enabled: bool) {
        let changed = if enabled {
            self.force_loaded.insert(pos)
        } else {
            self.force_loaded.remove(&pos)
        };
        if changed {
            self.reconcile_residency();
        }
    }

    /// 区块在当前维度是否应保持活跃（位于任一玩家视野窗口内，或被强制加载）。
    pub(in crate::authority) fn is_chunk_active(&self, pos: ChunkPos) -> bool {
        if self.is_force_loaded(pos) {
            return true;
        }
        let dim = &self.cur_dim;
        self.grants
            .in_active_window(pos, |id| self.dims.current(id).dim == *dim)
    }

    /// 对账当前维度的活跃集与最近使用游戏时间戳：
    /// - 离开全部玩家视野窗口且未被强制加载的活跃区块立即停放；
    /// - 位于窗口或强制加载内、仍驻留但处于停放态的区块立即唤醒（不重新挂载或读盘）；
    /// - 位于窗口或强制加载内且已驻留的区块刷新最后活跃游戏时间戳（不读取墙钟）。
    pub(in crate::authority) fn reconcile_residency(&mut self) {
        let now_ms = self.world.now_ms();
        let dim = self.cur_dim.clone();
        let resident: Vec<ChunkPos> = self
            .publications
            .read()
            .map(|map| map.keys().copied().collect())
            .unwrap_or_default();
        let loaded = self.wildlife.loaded_chunks();
        let force_loaded = &self.force_loaded;
        let load_tickets = &self.load_tickets;
        let dims = &self.dims;
        let (to_park, to_wake) = self.grants.with_active_windows(
            |id| dims.current(id).dim == dim,
            |is_in_window| {
                let active = |pos: ChunkPos| {
                    force_loaded.contains(&pos)
                        || load_tickets.is_protected(pos)
                        || is_in_window(pos)
                };
                let mut to_park = Vec::new();
                for pos in loaded {
                    if !active(pos) {
                        to_park.push(pos);
                    }
                }
                let mut to_wake = Vec::new();
                for pos in resident {
                    if active(pos) {
                        self.last_in_window.insert(pos, now_ms);
                        if !self.wildlife.is_loaded(pos) {
                            to_wake.push(pos);
                        }
                    }
                }
                (to_park, to_wake)
            },
        );
        for pos in to_park {
            self.wildlife.unload(pos);
        }
        for pos in to_wake {
            self.wildlife.load(pos);
        }
    }
}
