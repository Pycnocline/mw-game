//! 运行时系统 `base:player`：持有玩家状态表，经 `command_as` 提交差量。

use crate::{codec, commit, PlayerStage, PlayersState, PLAYER_ID};
use mw_items::ItemRegistry;
use mw_runtime::{Context, Stage, System, Wake};
use std::sync::Arc;

/// 可跨线程读取的快照：各玩家的修订。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlayersSnapshot {
    /// `(玩家号, 修订)`，按玩家号升序。
    pub revs: Vec<(u64, u64)>,
}

/// 玩家域系统。没有自驱动逻辑，状态只经 [`commit`] 改变。
pub struct PlayerSystem {
    pub(crate) state: PlayersState,
}

impl PlayerSystem {
    /// 空系统，使用给定物品表。
    pub fn new(reg: Arc<ItemRegistry>) -> Self {
        Self {
            state: PlayersState::new(reg),
        }
    }

    /// 以已有状态构造。
    pub fn with_state(state: PlayersState) -> Self {
        Self { state }
    }

    /// 只读状态。
    pub fn state(&self) -> &PlayersState {
        &self.state
    }

    /// 可写状态，供宿主在入场与离场时调用 `insert` 与 `remove`。
    pub fn state_mut(&mut self) -> &mut PlayersState {
        &mut self.state
    }
}

impl System for PlayerSystem {
    type Snapshot = PlayersSnapshot;

    fn name(&self) -> &'static str {
        PLAYER_ID
    }

    fn stage(&self) -> Stage {
        Stage::Sim
    }

    fn first_wake(&self) -> Wake {
        Wake::Idle
    }

    fn tick(&mut self, _ctx: &mut Context<'_>) -> Wake {
        Wake::Idle
    }

    /// 载荷是 [`PlayerStage`] 的编码，须只含在场的玩家，否则拒绝且状态不变。
    /// 回执输出是 `u32` 个数加各被写玩家的 `(玩家号, 新修订)`，小端。
    fn command_as(&mut self, _player: u64, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        let stage = <PlayerStage as mw_runtime::action::Stage>::decode(payload)?;
        if stage.players().any(|p| self.state.core(p).is_none()) {
            return Err("差量含不在场的玩家".into());
        }
        let ids: Vec<u64> = stage.players().collect();
        commit(&mut self.state, stage, now_ms);
        let mut w = mw_runtime::Writer::new();
        w.u32(ids.len() as u32);
        for id in ids {
            w.u64(id).u64(self.state.rev(id));
        }
        Ok(w.finish())
    }

    fn snapshot(&self) -> PlayersSnapshot {
        PlayersSnapshot {
            revs: self
                .state
                .ids()
                .map(|id| (id, self.state.rev(id)))
                .collect(),
        }
    }

    fn save(&self) -> Vec<u8> {
        codec::save_state(&self.state)
    }

    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != self.version() {
            return Err(format!("不支持的玩家系统版本 {version}"));
        }
        codec::restore_state(self.state.reg.clone(), bytes).map(Self::with_state)
    }
}
