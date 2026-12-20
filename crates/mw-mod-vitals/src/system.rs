//! 运行时系统 `base:vitals`：持有体征表，经 `command_as` 提交差量。

use crate::{codec, commit, VitalsConfig, VitalsStage, VitalsState, VITALS_ID};
use mw_runtime::action::Stage as _;
use mw_runtime::{Context, Stage, System, Wake};

/// 可跨线程读取的快照：各玩家的修订。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VitalsSnapshot {
    /// `(玩家号, 修订)`，按玩家号升序。
    pub revs: Vec<(u64, u64)>,
}

/// 体征域系统。没有自驱动逻辑：时间推进由宿主以 [`crate::Op::Tick`] 经差量送入。
pub struct VitalsSystem {
    state: VitalsState,
}

impl VitalsSystem {
    /// 空系统。
    pub fn new(cfg: VitalsConfig) -> Self {
        Self::with_state(VitalsState::new(cfg))
    }

    /// 以已有状态构造。
    pub fn with_state(state: VitalsState) -> Self {
        Self { state }
    }

    /// 只读状态。
    pub fn state(&self) -> &VitalsState {
        &self.state
    }

    /// 可写状态，供宿主在入场与离场时调用 `insert` 与 `remove`。
    pub fn state_mut(&mut self) -> &mut VitalsState {
        &mut self.state
    }
}

impl System for VitalsSystem {
    type Snapshot = VitalsSnapshot;

    fn name(&self) -> &'static str {
        VITALS_ID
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

    /// 载荷是 [`VitalsStage`] 的编码，须只含在场的玩家，否则拒绝且状态不变。
    /// 回执输出是 `u32` 个数加各被写玩家的 `(玩家号, 新修订)`，小端。
    fn command_as(&mut self, _player: u64, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        let stage = VitalsStage::decode(payload)?;
        if stage.players().any(|p| self.state.rec(p).is_none()) {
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

    fn snapshot(&self) -> VitalsSnapshot {
        VitalsSnapshot {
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
            return Err(format!("不支持的体征系统版本 {version}"));
        }
        codec::restore_state(self.state.cfg.clone(), bytes).map(Self::with_state)
    }
}
