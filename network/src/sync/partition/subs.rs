//! 订阅代次：每个（玩家，区块）一个单调的代次，授予与撤销都加一。
//!
//! 请求与续页都带客户端持有的订阅代次，服务端每次重新鉴权；撤权后旧代次的请求、续传游标和
//! 暂存快照都不再被承认，重新授权得到更大的新代次，客户端必须重新取完整快照。

use mw_session::PlayerId;
use mw_world::ChunkPos;
use std::collections::BTreeMap;

/// 鉴权结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// 允许，带当前订阅代次。
    Granted(u64),
    /// 未授权或已撤销。未授权与不存在的区块不作区分。
    NoAccess,
    /// 仍在授予中，但客户端持有的是更早一次订阅的代次（撤权后又重新授权）。
    /// 客户端应当清理并重新开始，服务端不能因此动这次订阅名下的暂存快照。
    Stale,
}

#[derive(Clone, Copy, Debug)]
struct Sub {
    epoch: u64,
    granted: bool,
}

/// 订阅代次表。撤销后记录保留（授予时才能给出严格更大的代次），玩家离线时用 `forget_player` 清掉。
#[derive(Debug, Default)]
pub struct Subscriptions {
    subs: BTreeMap<(PlayerId, ChunkPos), Sub>,
}

impl Subscriptions {
    /// 空表。
    pub fn new() -> Self {
        Self::default()
    }

    /// 授予视野。已在授予中则原样返回当前代次；否则代次加一并返回。
    pub fn grant(&mut self, player: PlayerId, chunk: ChunkPos) -> u64 {
        let s = self.subs.entry((player, chunk)).or_insert(Sub {
            epoch: 0,
            granted: false,
        });
        if !s.granted {
            s.epoch += 1;
            s.granted = true;
        }
        s.epoch
    }

    /// 撤销视野，返回是否确实撤销了一个授予中的订阅。代次加一，使一切旧请求失效。
    pub fn revoke(&mut self, player: PlayerId, chunk: ChunkPos) -> bool {
        match self.subs.get_mut(&(player, chunk)) {
            Some(s) if s.granted => {
                s.granted = false;
                s.epoch += 1;
                true
            }
            _ => false,
        }
    }

    /// 撤销玩家的全部订阅，返回被撤销的区块（用于清理暂存快照）。
    pub fn revoke_player(&mut self, player: PlayerId) -> Vec<ChunkPos> {
        let mut out = Vec::new();
        for ((p, c), s) in self.subs.range_mut((player, MIN)..=(player, MAX)) {
            debug_assert_eq!(*p, player);
            if s.granted {
                s.granted = false;
                s.epoch += 1;
                out.push(*c);
            }
        }
        out
    }

    /// 鉴权。`client_epoch` 为 0 表示首次请求，没有持有任何代次。
    pub fn authorize(&self, player: PlayerId, chunk: ChunkPos, client_epoch: u64) -> Access {
        match self.subs.get(&(player, chunk)) {
            Some(s) if s.granted && (client_epoch == 0 || client_epoch == s.epoch) => {
                Access::Granted(s.epoch)
            }
            Some(s) if s.granted => Access::Stale,
            _ => Access::NoAccess,
        }
    }

    /// 当前已失效的订阅代次上界。只反映该玩家自己的授权历史，不查询区块内容。
    pub(crate) fn revoked_through(&self, player: PlayerId, chunk: ChunkPos) -> u64 {
        self.subs
            .get(&(player, chunk))
            .map_or(0, |s| s.epoch - u64::from(s.granted))
    }

    /// 玩家离线：删除其全部记录。之后重新上线再授予时代次从 1 重新开始，所以调用方须同时
    /// 丢弃该玩家的暂存快照，客户端也会因连接重建而丢弃本地状态。
    pub fn forget_player(&mut self, player: PlayerId) {
        self.subs.retain(|(p, _), _| *p != player);
    }

    /// 宿主区分从未订阅和已撤权的区块，避免动态授权覆盖旧的撤销记录。
    pub(crate) fn epoch(&self, player: PlayerId, chunk: ChunkPos) -> Option<u64> {
        self.subs.get(&(player, chunk)).map(|s| s.epoch)
    }

    /// 记录数。
    pub fn len(&self) -> usize {
        self.subs.len()
    }

    /// 是否为空。
    pub fn is_empty(&self) -> bool {
        self.subs.is_empty()
    }
}

const MIN: ChunkPos = ChunkPos {
    x: i32::MIN,
    y: i32::MIN,
    z: i32::MIN,
};
const MAX: ChunkPos = ChunkPos {
    x: i32::MAX,
    y: i32::MAX,
    z: i32::MAX,
};
