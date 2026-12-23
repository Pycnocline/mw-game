//! 玩家实时视野窗口查询：区分“窗口内活跃”与“精确授权/出生块”。

use super::AuthorityGrants;
use mw_session::PlayerId;
use mw_world::ChunkPos;
use std::collections::BTreeSet;

impl AuthorityGrants {
    /// 处于 `in_dim` 返回真的玩家当前的视野中心区块列表（确定性升序）。
    pub(in crate::authority) fn active_centers_in(
        &self,
        mut in_dim: impl FnMut(PlayerId) -> bool,
    ) -> Vec<ChunkPos> {
        self.regions
            .centers
            .read()
            .map(|map| {
                map.iter()
                    .filter(|(&id, w)| w.center.is_some() && in_dim(id))
                    .filter_map(|(_, w)| w.center)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// 区块此刻是否被至少一名符合 `in_dim` 条件的玩家的视野窗口覆盖（不含出生/精确授权兜底）。
    ///
    /// 非区域模式下没有玩家窗口中心，仅固定精确授权集合中的区块视为常驻活跃。
    pub(in crate::authority) fn in_active_window(
        &self,
        pos: ChunkPos,
        in_dim: impl FnMut(PlayerId) -> bool,
    ) -> bool {
        self.with_active_windows(in_dim, |check| check(pos))
    }

    /// 在一次读锁内批量判定区块是否位于符合 `in_dim` 条件的玩家视野窗口内。
    ///
    /// 仅以实时窗口为准，不包含区域模式下的出生/精确授权兜底；
    /// 非区域模式没有窗口中心，返回该维度下固定精确授权集合内的区块。
    pub(in crate::authority) fn with_active_windows<R>(
        &self,
        mut in_dim: impl FnMut(PlayerId) -> bool,
        f: impl FnOnce(&dyn Fn(ChunkPos) -> bool) -> R,
    ) -> R {
        if !self.regional() {
            let active_players: BTreeSet<PlayerId> = self
                .visible
                .iter()
                .map(|&(id, _)| id)
                .filter(|&id| in_dim(id) && self.policy.check_allowed(id).is_ok())
                .collect();
            let check = |pos: ChunkPos| {
                active_players
                    .iter()
                    .any(|&id| self.visible.contains(&(id, pos)))
            };
            return f(&check);
        }
        let Ok(guard) = self.regions.centers.read() else {
            return f(&|_| false);
        };
        let active: Vec<_> = guard
            .iter()
            .filter(|(&id, w)| {
                w.center.is_some() && in_dim(id) && self.policy.check_allowed(id).is_ok()
            })
            .collect();
        let check = |pos: ChunkPos| {
            active
                .iter()
                .any(|&(id, w)| w.epoch(pos).is_some() && self.ruled(*id, pos, false))
        };
        f(&check)
    }

    /// 区块是否处于任一玩家授权或当前窗口内（供既有窗口回归测试核对）。
    #[cfg(test)]
    pub(in crate::authority) fn in_use(&self, pos: ChunkPos) -> bool {
        let members = self.open.iter().flat_map(|o| o.directory.members());
        (self.regions.rules.keys().copied())
            .chain(members.map(PlayerId))
            .any(|id| self.permits(id, pos, false))
    }

    /// 所有当前激活区域视距窗口的中心区块坐标（供既有挂载测试核对）。
    #[cfg(test)]
    pub(in crate::authority) fn active_centers(&self) -> Vec<ChunkPos> {
        self.regions
            .centers
            .read()
            .map(|map| map.values().filter_map(|w| w.center).collect())
            .unwrap_or_default()
    }
}
