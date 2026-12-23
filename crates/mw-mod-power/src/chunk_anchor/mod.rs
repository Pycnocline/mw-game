//! 区块锚设备机制：复用 `mw-world` 内部加载票接口实现通电常驻、断电 60 秒宽限与复电恢复。
//!
//! 职责边界：
//! - 只负责设备状态机、宽限计时、加载票申请/续期/撤销适配与独立版本号编解码；
//! - 不自建第二套电网：宿主在统一结算边界（如 `Blocks::settle` / `settle_shared`）算出供电判定后调用
//!   [`ChunkAnchors::sync_dimension`]；
//! - 不登记方块、贴图、配方或界面，也不直接依赖客户端或网络层，供单机与服务端共用；
//! - 全部计时依赖调用方传入的整数游戏毫秒，暂停不推进，与帧率和线程数无关。

mod codec;
mod step;
mod types;

pub use types::{
    AnchorChange, AnchorError, AnchorKey, AnchorState, ChunkAnchor, ChunkAnchorView,
    CHUNK_ANCHOR_DOMAIN, CHUNK_ANCHOR_GRACE_MS, CHUNK_ANCHOR_RADIUS_H, CHUNK_ANCHOR_RADIUS_V,
    CHUNK_ANCHOR_VERSION, LOCAL_OWNER_ID,
};

use mw_world::{in_horizontal_bounds, BlockPos, LoadTickets, TicketSource};
use std::collections::BTreeMap;
use step::{remove_owned_ticket, step_anchor};

/// 多维度区块锚集合，负责维护设备状态并与各维度的 [`LoadTickets`] 协同。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChunkAnchors {
    pub(crate) anchors: BTreeMap<AnchorKey, ChunkAnchor>,
    pub(crate) dim_now_ms: BTreeMap<String, u64>,
}

impl ChunkAnchors {
    /// 创建空的区块锚集合。
    pub fn new() -> Self {
        Self::default()
    }

    /// 全部维度中最近一次同步或操作记录的最大整数游戏毫秒。
    pub fn last_now_ms(&self) -> u64 {
        self.dim_now_ms.values().copied().max().unwrap_or(0)
    }

    /// 指定维度最近一次同步或操作记录的整数游戏毫秒（无记录时为 `0`）。
    pub fn dimension_now_ms(&self, dimension: &str) -> u64 {
        self.dim_now_ms.get(dimension).copied().unwrap_or(0)
    }

    fn advance_dim_clock(&mut self, dimension: &str, now_ms: u64) -> u64 {
        let next = self.dimension_now_ms(dimension).max(now_ms);
        self.dim_now_ms.insert(dimension.into(), next);
        next
    }

    /// 当前已登记的区块锚数量。
    pub fn len(&self) -> usize {
        self.anchors.len()
    }

    /// 是否没有任何区块锚。
    pub fn is_empty(&self) -> bool {
        self.anchors.is_empty()
    }

    /// 查询指定维度和坐标的区块锚。
    pub fn get(&self, dimension: &str, pos: BlockPos) -> Option<&ChunkAnchor> {
        let key = AnchorKey::new(dimension, pos);
        self.anchors.get(&key)
    }

    /// 按维度名与世界坐标字典序遍历全部区块锚。
    pub fn list(&self) -> impl Iterator<Item = &ChunkAnchor> {
        self.anchors.values()
    }

    /// 遍历指定维度中的全部区块锚（按坐标字典序）。
    pub fn list_in_dimension<'a>(
        &'a self,
        dimension: &'a str,
    ) -> impl Iterator<Item = &'a ChunkAnchor> {
        self.anchors
            .values()
            .filter(move |anchor| anchor.dimension == dimension)
    }

    /// 生成全部区块锚在 `now_ms` 时刻的只读视图列表。
    pub fn snapshot(&self, now_ms: u64) -> Vec<ChunkAnchorView> {
        self.anchors
            .values()
            .map(|anchor| anchor.view(now_ms))
            .collect()
    }

    /// 放置一台区块锚并为放置者开启水平 `1`、垂直 `1`（`3×3×3`）的内部加载票。
    ///
    /// - 若 `powered` 为 `true`，开出的票无到期时间；
    /// - 若 `powered` 为 `false`，立即进入 60 秒游戏时间宽限期；
    /// - 若超出世界或玩家强制加载预算，返回 [`AnchorError::Ticket`] 且不写入设备记录。
    pub fn place(
        &mut self,
        dimension: impl Into<String>,
        pos: BlockPos,
        owner: u64,
        now_ms: u64,
        powered: bool,
        tickets: &mut LoadTickets,
    ) -> Result<ChunkAnchor, AnchorError> {
        let dimension = dimension.into();
        if dimension.is_empty() {
            return Err(AnchorError::EmptyDimension);
        }
        if owner == 0 {
            return Err(AnchorError::InvalidOwner);
        }
        if !in_horizontal_bounds(i64::from(pos.x), i64::from(pos.z)) {
            return Err(AnchorError::OutOfBounds(pos));
        }
        let key = AnchorKey::new(dimension.clone(), pos);
        if self.anchors.contains_key(&key) {
            return Err(AnchorError::AlreadyExists { dimension, pos });
        }
        let expires_at_ms = (!powered).then_some(now_ms.saturating_add(CHUNK_ANCHOR_GRACE_MS));
        let ticket = tickets.add(
            TicketSource::Internal,
            owner,
            pos.chunk(),
            CHUNK_ANCHOR_RADIUS_H,
            CHUNK_ANCHOR_RADIUS_V,
            expires_at_ms,
            now_ms,
        )?;
        let state = if powered {
            AnchorState::Powered
        } else {
            AnchorState::Grace {
                unpowered_since_ms: now_ms,
            }
        };
        let anchor = ChunkAnchor {
            dimension: dimension.clone(),
            pos,
            owner,
            state,
            ticket_id: Some(ticket.id),
        };
        self.anchors.insert(key, anchor.clone());
        self.advance_dim_clock(&dimension, now_ms);
        Ok(anchor)
    }

    /// 拆除指定维度与坐标的区块锚，并立即撤销其关联的加载票。
    pub fn remove(
        &mut self,
        dimension: &str,
        pos: BlockPos,
        tickets: &mut LoadTickets,
    ) -> Result<ChunkAnchor, AnchorError> {
        let key = AnchorKey::new(dimension, pos);
        let Some(anchor) = self.anchors.remove(&key) else {
            return Err(AnchorError::NotFound {
                dimension: dimension.into(),
                pos,
            });
        };
        remove_owned_ticket(&anchor, tickets);
        Ok(anchor)
    }

    /// 在游戏时刻 `now_ms` 推进指定维度内所有区块锚的供电与宽限状态。
    ///
    /// - 仅使用整数游戏毫秒 `now_ms`；若 `now_ms < last_now_ms`（时钟回退），按 `last_now_ms` 处理；
    /// - 先处理宽限到期（`unpowered_since_ms + 60_000 <= now_ms`），再依据 `is_powered` 处理断电、
    ///   宽限内复电或失效后重新申请；
    /// - 若关联票据在外部被移除，会按当前状态安全恢复或转入 `WaitingBudget`。
    pub fn sync_dimension(
        &mut self,
        dimension: &str,
        now_ms: u64,
        tickets: &mut LoadTickets,
        mut is_powered: impl FnMut(&ChunkAnchor) -> bool,
    ) -> Vec<AnchorChange> {
        let keys: Vec<AnchorKey> = self
            .anchors
            .keys()
            .filter(|k| k.dimension == dimension)
            .cloned()
            .collect();
        if keys.is_empty() && !self.dim_now_ms.contains_key(dimension) {
            return Vec::new();
        }
        let effective_now = self.advance_dim_clock(dimension, now_ms);
        let mut changes = Vec::new();
        for key in keys {
            let Some(anchor) = self.anchors.get_mut(&key) else {
                continue;
            };
            let before = anchor.state.clone();
            let before_ticket = anchor.ticket_id;
            let powered = is_powered(anchor);
            step_anchor(anchor, effective_now, powered, tickets);
            if anchor.state != before || anchor.ticket_id != before_ticket {
                changes.push(AnchorChange {
                    key,
                    before,
                    after: anchor.state.clone(),
                    ticket_id: anchor.ticket_id,
                });
            }
        }
        changes
    }

    /// 在不改变供电状态的前提下对账并修复某维度已加载的票据引用（如读档后校验过期或缺失票）。
    ///
    /// `WaitingBudget` 状态会保留并尝试重新开票（预算仍满保持原状态及原因，空出则恢复 `Powered`）。
    pub fn reconcile_dimension(
        &mut self,
        dimension: &str,
        now_ms: u64,
        tickets: &mut LoadTickets,
    ) -> Vec<AnchorChange> {
        let effective_now = self.dimension_now_ms(dimension).max(now_ms);
        self.sync_dimension(dimension, effective_now, tickets, |anchor| {
            matches!(
                anchor.state,
                AnchorState::Powered | AnchorState::WaitingBudget { .. }
            )
        })
    }
}

#[cfg(test)]
mod tests;
