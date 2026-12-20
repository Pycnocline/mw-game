//! 服务端维度门禁：每个玩家当前所在维度与维度代次，以及请求判定。

use super::DimScope;
use crate::RequestError;
use mw_session::PlayerId;
use mw_worldgen::dimension::DimensionId;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, MutexGuard};

/// 请求被门禁拒绝的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rejection {
    /// 存档没有声明这个维度。
    UnknownDimension,
    /// 维度已声明，但权威端还没有它的模拟实例，不能读写。
    NotMounted,
    /// 请求的代次低于玩家当前代次：玩家已切走，旧请求不得生效。
    Stale {
        /// 玩家当前的代次。
        current: u64,
    },
    /// 请求的维度或代次与玩家当前状态不符，且不是迟到的旧请求。
    Mismatch,
}

impl Rejection {
    /// 映射到线缆上的状态：迟到的旧请求用专门状态，其余按业务拒绝。
    pub fn status(&self) -> RequestError {
        match self {
            Self::Stale { .. } => RequestError::StaleDimension,
            _ => RequestError::Rejected,
        }
    }
}

impl std::fmt::Display for Rejection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownDimension => f.write_str("unknown dimension"),
            Self::NotMounted => f.write_str("dimension is not mounted"),
            Self::Stale { current } => write!(f, "stale dimension epoch (current {current})"),
            Self::Mismatch => f.write_str("dimension scope does not match the player"),
        }
    }
}

impl std::error::Error for Rejection {}

struct Inner {
    hosted: BTreeSet<DimensionId>,
    mounted: BTreeSet<DimensionId>,
    players: BTreeMap<PlayerId, DimScope>,
}

/// 维度门禁。主维度永远已声明且已挂载；额外维度须先 [`declare`](Self::declare)，
/// 再在拥有模拟实例后 [`mount`](Self::mount)。线程安全，请求线程与模拟线程共用一份。
pub struct DimGate(Mutex<Inner>);

impl Default for DimGate {
    fn default() -> Self {
        Self::new([])
    }
}

impl DimGate {
    /// 以存档声明的额外维度建立门禁；主维度自动加入。
    pub fn new(declared: impl IntoIterator<Item = DimensionId>) -> Self {
        let main = DimensionId::main();
        let mut hosted: BTreeSet<_> = declared.into_iter().collect();
        hosted.insert(main.clone());
        Self(Mutex::new(Inner {
            hosted,
            mounted: BTreeSet::from([main]),
            players: BTreeMap::new(),
        }))
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 声明一个存档里存在的维度；重复声明无副作用。
    pub fn declare(&self, dim: DimensionId) {
        self.lock().hosted.insert(dim);
    }

    /// 标记维度已有模拟实例，之后才接受它的读写。未声明的维度会被先声明。
    ///
    /// 目前只有主维度拥有权威模拟实例；额外维度的实例表由后续步骤接线，在此之前不对外开放，
    /// 以免一个“已挂载”的额外维度把请求落到主维度的世界上。
    pub fn mount(&self, dim: DimensionId) {
        let mut inner = self.lock();
        inner.hosted.insert(dim.clone());
        inner.mounted.insert(dim);
    }

    /// 玩家当前作用域；没有记录的玩家在主维度、代次 0。
    pub fn current(&self, player: PlayerId) -> DimScope {
        self.lock()
            .players
            .get(&player)
            .cloned()
            .unwrap_or_else(DimScope::main)
    }

    /// 玩家切换维度：代次加一并返回新作用域。切到当前所在维度同样加一，使在途旧请求失效。
    pub fn switch(&self, player: PlayerId, dim: DimensionId) -> Result<DimScope, Rejection> {
        let mut inner = self.lock();
        if !inner.hosted.contains(&dim) {
            return Err(Rejection::UnknownDimension);
        }
        let epoch = inner
            .players
            .get(&player)
            .map_or(1, |scope| scope.epoch.saturating_add(1));
        let scope = DimScope::new(dim, epoch);
        inner.players.insert(player, scope.clone());
        Ok(scope)
    }

    /// 维度是否已声明且已挂载（拥有模拟实例，接受读写）。
    pub fn is_mounted(&self, dim: &DimensionId) -> bool {
        let inner = self.lock();
        inner.hosted.contains(dim) && inner.mounted.contains(dim)
    }

    /// 玩家登录时按存档里的所在维度恢复作用域：只在该玩家还没有记录、且维度已挂载时生效，
    /// 代次从 1 起，客户端随后经 `MWJ1` 读到它。返回是否已恢复。
    pub fn restore(&self, player: PlayerId, dim: DimensionId) -> bool {
        let mut inner = self.lock();
        if inner.players.contains_key(&player)
            || !inner.hosted.contains(&dim)
            || !inner.mounted.contains(&dim)
        {
            return false;
        }
        inner.players.insert(player, DimScope::new(dim, 1));
        true
    }

    /// 玩家下线后丢弃其记录；重连者回到主维度、代次 0，因此客户端必须在重连后重新读取作用域。
    pub fn forget(&self, player: PlayerId) {
        self.lock().players.remove(&player);
    }

    /// 判定会改变或读取该维度当前状态的请求（写命令、区块读取、加载需求）。
    pub fn admit(&self, player: PlayerId, scope: &DimScope) -> Result<(), Rejection> {
        let inner = self.lock();
        if !inner.hosted.contains(&scope.dim) {
            return Err(Rejection::UnknownDimension);
        }
        let main = DimScope::main();
        let current = inner.players.get(&player).unwrap_or(&main);
        if scope.epoch < current.epoch {
            return Err(Rejection::Stale {
                current: current.epoch,
            });
        }
        if scope != current {
            return Err(Rejection::Mismatch);
        }
        if !inner.mounted.contains(&scope.dim) {
            return Err(Rejection::NotMounted);
        }
        Ok(())
    }

    /// 判定只核对历史结果的请求（回执查询）：迟到的旧代次也允许，因为它询问的是当时已发出的操作。
    /// 声明过的维度即可，未来的代次不可能存在。
    pub fn admit_history(&self, player: PlayerId, scope: &DimScope) -> Result<(), Rejection> {
        let inner = self.lock();
        if !inner.hosted.contains(&scope.dim) {
            return Err(Rejection::UnknownDimension);
        }
        let main = DimScope::main();
        let current = inner.players.get(&player).unwrap_or(&main);
        if scope.epoch > current.epoch {
            return Err(Rejection::Mismatch);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dim(text: &str) -> DimensionId {
        DimensionId::parse(text).unwrap()
    }

    #[test]
    fn switching_bumps_the_epoch_and_stales_old_requests() {
        let gate = DimGate::new([dim("expedition:deep")]);
        let p = PlayerId(1);
        let first = DimScope::main();
        assert_eq!(gate.admit(p, &first), Ok(()));
        let away = gate.switch(p, dim("expedition:deep")).unwrap();
        assert_eq!(away.epoch, 1);
        assert_eq!(
            gate.admit(p, &first),
            Err(Rejection::Stale { current: 1 }),
            "切走后旧请求迟到"
        );
        let back = gate.switch(p, DimensionId::main()).unwrap();
        assert_eq!(back.epoch, 2);
        assert_eq!(gate.admit(p, &first), Err(Rejection::Stale { current: 2 }));
        assert_eq!(gate.admit(p, &back), Ok(()));
    }

    #[test]
    fn players_are_independent_and_future_epochs_are_refused() {
        let gate = DimGate::default();
        gate.switch(PlayerId(1), DimensionId::main()).unwrap();
        assert_eq!(gate.admit(PlayerId(2), &DimScope::main()), Ok(()));
        let ahead = DimScope::new(DimensionId::main(), 5);
        assert_eq!(gate.admit(PlayerId(2), &ahead), Err(Rejection::Mismatch));
        assert_eq!(
            gate.admit_history(PlayerId(2), &ahead),
            Err(Rejection::Mismatch)
        );
    }

    #[test]
    fn unknown_unmounted_and_wrong_dimension_are_distinct() {
        let gate = DimGate::new([dim("expedition:deep")]);
        let p = PlayerId(1);
        let unknown = DimScope::new(dim("expedition:other"), 0);
        assert_eq!(gate.admit(p, &unknown), Err(Rejection::UnknownDimension));
        assert_eq!(
            gate.switch(p, dim("expedition:other")),
            Err(Rejection::UnknownDimension)
        );
        // 同代次但维度不是玩家当前所在：不是迟到的旧请求，按不符处理。
        let wrong = DimScope::new(dim("expedition:deep"), 0);
        assert_eq!(gate.admit(p, &wrong), Err(Rejection::Mismatch));
        let scope = gate.switch(p, dim("expedition:deep")).unwrap();
        assert_eq!(gate.admit(p, &scope), Err(Rejection::NotMounted));
        gate.mount(dim("expedition:deep"));
        assert_eq!(gate.admit(p, &scope), Ok(()));
    }

    #[test]
    fn history_queries_survive_a_switch() {
        let gate = DimGate::new([dim("expedition:deep")]);
        let p = PlayerId(1);
        let old = DimScope::main();
        gate.switch(p, dim("expedition:deep")).unwrap();
        assert_eq!(gate.admit_history(p, &old), Ok(()));
        gate.forget(p);
        assert_eq!(gate.current(p), DimScope::main());
    }

    #[test]
    fn rejection_maps_to_wire_status() {
        assert_eq!(
            Rejection::Stale { current: 3 }.status(),
            RequestError::StaleDimension
        );
        assert_eq!(Rejection::NotMounted.status(), RequestError::Rejected);
    }
}
