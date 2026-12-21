//! 家标记：每名玩家 1 个，回家 10 秒不受伤引导，冷却 10 分钟，并给出预热剩余秒数。
//! 预热与冷却的时钟由 [`crate::Homes`] 持有，这里只管“每人一个”与剩余秒数显示。

use crate::{HomeError, HomeEvent, Homes, PlayerId, HOME_WARMUP_MS};
use mw_world::BlockPos;
use std::collections::BTreeMap;

/// 家标记错误。
#[derive(Debug, PartialEq, Eq)]
pub enum AnchorError {
    /// 已有一个家标记，须先拆掉。
    AlreadyPlaced {
        /// 已有标记的位置。
        at: BlockPos,
    },
}

/// 全体玩家的家标记与预热倒计时。
#[derive(Default, Debug)]
pub struct HomeAnchors {
    at: BTreeMap<PlayerId, BlockPos>,
    ready: BTreeMap<PlayerId, u64>,
}

impl HomeAnchors {
    /// 空表。
    pub fn new() -> Self {
        Self::default()
    }

    /// 放置家标记并设为回家点；每名玩家只能有 1 个。
    pub fn place(
        &mut self,
        homes: &mut Homes,
        p: PlayerId,
        at: BlockPos,
    ) -> Result<(), AnchorError> {
        if let Some(&old) = self.at.get(&p) {
            return Err(AnchorError::AlreadyPlaced { at: old });
        }
        homes.set_home(p, at);
        self.at.insert(p, at);
        Ok(())
    }

    /// 玩家当前的家标记位置。
    pub fn anchor_of(&self, p: PlayerId) -> Option<BlockPos> {
        self.at.get(&p).copied()
    }

    /// 拆掉家标记：回家点失效，进行中的预热取消。返回原位置。
    pub fn remove(&mut self, homes: &mut Homes, p: PlayerId) -> Option<BlockPos> {
        let old = self.at.remove(&p)?;
        self.ready.remove(&p);
        homes.on_damage(p);
        Some(old)
    }

    /// 开始回家引导；没有家标记按 [`HomeError::NoHome`]。
    pub fn begin(&mut self, homes: &mut Homes, p: PlayerId, now_ms: u64) -> Result<(), HomeError> {
        if !self.at.contains_key(&p) {
            return Err(HomeError::NoHome);
        }
        homes.begin(p, now_ms)?;
        self.ready.insert(p, now_ms + HOME_WARMUP_MS);
        Ok(())
    }

    /// 玩家受到攻击：取消引导，不进入冷却。
    pub fn on_damage(&mut self, homes: &mut Homes, p: PlayerId) {
        self.ready.remove(&p);
        homes.on_damage(p);
    }

    /// 推进：引导结束返回传送目标。
    pub fn poll(&mut self, homes: &mut Homes, p: PlayerId, now_ms: u64) -> HomeEvent {
        if !self.at.contains_key(&p) {
            return HomeEvent::None;
        }
        let ev = homes.poll(p, now_ms);
        if ev != HomeEvent::None {
            self.ready.remove(&p);
        }
        ev
    }

    /// 预热剩余整秒（向上取整），没有在引导则为 None。
    pub fn warmup_left_secs(&self, p: PlayerId, now_ms: u64) -> Option<u64> {
        let ready = *self.ready.get(&p)?;
        Some(ready.saturating_sub(now_ms).div_ceil(1000))
    }
}
