//! 强制加载票据纯规则：单机与服务端共用同一套来源、预算、到期与去重逻辑。
//!
//! 只依赖整数游戏毫秒与区块坐标，不读取墙钟，不依赖图形或玩法包。

mod types;

pub use types::{
    LoadTicket, TicketBudget, TicketError, TicketSource, DEFAULT_PLAYER_TICKET_LIMIT,
    DEFAULT_SPAWN_LOAD_RADIUS, DEFAULT_TICKET_VERTICAL_RADIUS, DEFAULT_WORLD_TICKET_LIMIT,
    LOAD_TICKETS_DOMAIN, LOAD_TICKETS_VERSION, MAX_TICKET_RADIUS,
};

use crate::coords::ChunkPos;
use std::collections::{BTreeMap, BTreeSet};

/// 一个维度的加载票集合，维护去重后的强制区块并集与预算约束。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadTickets {
    pub(crate) budget: TicketBudget,
    pub(crate) next_id: u64,
    pub(crate) rev: u64,
    pub(crate) tickets: BTreeMap<u64, LoadTicket>,
    pub(crate) covered: BTreeSet<ChunkPos>,
}

impl Default for LoadTickets {
    fn default() -> Self {
        Self::new(TicketBudget::default())
    }
}

impl LoadTickets {
    /// 创建带指定预算上限的空加载票集合。
    pub fn new(budget: TicketBudget) -> Self {
        Self {
            budget,
            next_id: 1,
            rev: 0,
            tickets: BTreeMap::new(),
            covered: BTreeSet::new(),
        }
    }

    /// 当前预算上限。
    pub fn budget(&self) -> TicketBudget {
        self.budget
    }

    /// 调整预算上限（不主动删除既有票据，仅影响后续新增）。
    pub fn set_budget(&mut self, budget: TicketBudget) {
        self.budget = budget;
    }

    /// 集合变更修订号，每次成功增删改或到期清理递增。
    pub fn rev(&self) -> u64 {
        self.rev
    }

    /// 设置或关闭出生区常驻票。`radius_h == 0` 时移除所有出生区票并返回 `Ok(None)`。
    pub fn set_spawn(
        &mut self,
        center: ChunkPos,
        radius_h: u8,
        radius_v: u8,
    ) -> Result<Option<u64>, TicketError> {
        if radius_h == 0 {
            self.remove_matching(|t| t.source == TicketSource::Spawn);
            return Ok(None);
        }
        let mut next = self.clone();
        next.tickets.retain(|_, t| t.source != TicketSource::Spawn);
        next.rebuild_covered();
        let ticket = next.add_checked(TicketSource::Spawn, 0, center, radius_h, radius_v, None)?;
        *self = next;
        Ok(Some(ticket.id))
    }

    /// 在 `now_ms` 时刻新增一张加载票；超出预算时原子拒绝，不修改既有状态。
    #[allow(clippy::too_many_arguments)]
    pub fn add(
        &mut self,
        source: TicketSource,
        owner: u64,
        center: ChunkPos,
        radius_h: u8,
        radius_v: u8,
        expires_at_ms: Option<u64>,
        now_ms: u64,
    ) -> Result<LoadTicket, TicketError> {
        let mut next = self.clone();
        next.expire(now_ms);
        let ticket = next.add_checked(source, owner, center, radius_h, radius_v, expires_at_ms)?;
        *self = next;
        Ok(ticket)
    }

    /// 给既有票据续期（`None` 转为永久票）；若票据不存在则返回 [`TicketError::NotFound`]。
    pub fn renew(
        &mut self,
        id: u64,
        expires_at_ms: Option<u64>,
    ) -> Result<LoadTicket, TicketError> {
        let Some(ticket) = self.tickets.get_mut(&id) else {
            return Err(TicketError::NotFound(id));
        };
        ticket.expires_at_ms = expires_at_ms;
        let out = *ticket;
        self.rev = self.rev.wrapping_add(1);
        Ok(out)
    }

    /// 按编号查询单条加载票。
    pub fn get(&self, id: u64) -> Option<LoadTicket> {
        self.tickets.get(&id).copied()
    }

    /// 按编号移除票据。
    pub fn remove(&mut self, id: u64) -> Option<LoadTicket> {
        let removed = self.tickets.remove(&id)?;
        self.rebuild_covered();
        self.rev = self.rev.wrapping_add(1);
        Some(removed)
    }

    /// 移除指定中心区块的票据（`owner` 为 `Some` 时仅删该所有者的票）。
    pub fn remove_at(&mut self, center: ChunkPos, owner: Option<u64>) -> Vec<LoadTicket> {
        self.remove_matching(|t| t.center == center && owner.is_none_or(|o| t.owner == o))
    }

    /// 移除所有满足条件的票据，返回被移除列表（按编号升序）。
    pub fn remove_matching(
        &mut self,
        mut pred: impl FnMut(&LoadTicket) -> bool,
    ) -> Vec<LoadTicket> {
        let ids: Vec<u64> = self
            .tickets
            .values()
            .filter(|t| pred(t))
            .map(|t| t.id)
            .collect();
        if ids.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(t) = self.tickets.remove(&id) {
                out.push(t);
            }
        }
        self.rebuild_covered();
        self.rev = self.rev.wrapping_add(1);
        out
    }

    /// 清理所有在游戏时刻 `now_ms` 已到期的票据（`expires_at_ms <= now_ms`）。
    pub fn expire(&mut self, now_ms: u64) -> Vec<LoadTicket> {
        self.remove_matching(|t| t.is_expired(now_ms))
    }

    /// 判断 `pos` 当前是否被任一加载票覆盖。
    pub fn is_forced(&self, pos: ChunkPos) -> bool {
        self.covered.contains(&pos)
    }

    /// 当前所有强制加载区块的去重并集。
    pub fn forced_chunks(&self) -> &BTreeSet<ChunkPos> {
        &self.covered
    }

    /// 按编号升序返回当前所有加载票。
    pub fn list(&self) -> Vec<LoadTicket> {
        self.tickets.values().copied().collect()
    }

    /// 返回覆盖 `pos` 的所有加载票（按编号升序）。
    pub fn tickets_covering(&self, pos: ChunkPos) -> Vec<LoadTicket> {
        self.tickets
            .values()
            .copied()
            .filter(|t| t.covers(pos))
            .collect()
    }

    /// 当前世界去重强制区块总数。
    pub fn world_chunk_count(&self) -> usize {
        self.covered.len()
    }

    /// 指定所有者的去重强制区块数。
    pub fn player_chunk_count(&self, owner: u64) -> usize {
        let mut set = BTreeSet::new();
        for t in self.tickets.values().filter(|t| t.owner == owner) {
            if let Ok(chunks) = t.try_chunks() {
                set.extend(chunks);
            }
        }
        set.len()
    }

    fn add_checked(
        &mut self,
        source: TicketSource,
        owner: u64,
        center: ChunkPos,
        radius_h: u8,
        radius_v: u8,
        expires_at_ms: Option<u64>,
    ) -> Result<LoadTicket, TicketError> {
        while self.tickets.contains_key(&self.next_id) || self.next_id == 0 {
            self.next_id = self.next_id.wrapping_add(1).max(1);
        }
        let candidate = LoadTicket {
            id: self.next_id,
            source,
            owner,
            center,
            radius_h,
            radius_v,
            expires_at_ms,
        };
        let chunks = candidate.try_chunks()?;
        if owner != 0 {
            let mut player_set = BTreeSet::new();
            for t in self.tickets.values().filter(|t| t.owner == owner) {
                if let Ok(existing) = t.try_chunks() {
                    player_set.extend(existing);
                }
            }
            player_set.extend(chunks.iter().copied());
            if player_set.len() > self.budget.player_limit {
                return Err(TicketError::PlayerLimitExceeded {
                    owner,
                    next: player_set.len(),
                    limit: self.budget.player_limit,
                });
            }
        }
        let mut world_set = self.covered.clone();
        world_set.extend(chunks);
        if world_set.len() > self.budget.world_limit {
            return Err(TicketError::WorldLimitExceeded {
                next: world_set.len(),
                limit: self.budget.world_limit,
            });
        }
        self.next_id = self.next_id.saturating_add(1).max(1);
        self.tickets.insert(candidate.id, candidate);
        self.covered = world_set;
        self.rev = self.rev.wrapping_add(1);
        Ok(candidate)
    }

    pub(crate) fn rebuild_covered(&mut self) {
        self.covered.clear();
        for t in self.tickets.values() {
            if let Ok(chunks) = t.try_chunks() {
                self.covered.extend(chunks);
            }
        }
    }
}
