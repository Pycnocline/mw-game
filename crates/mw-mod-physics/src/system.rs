//! 运行时系统 `base:physics`：持有物理状态，经 `command` 提交差量。

use crate::{codec, commit, PhysicsStage, PhysicsState, PHYSICS_ID};
use mw_runtime::{Context, Stage, System, Wake};

/// 可跨线程读取的快照。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PhysicsSnapshot {
    /// 内存修订。
    pub rev: u64,
    /// 现时游戏毫秒。
    pub now_ms: u64,
    /// 待更新的流体格数。
    pub pending_fluid: usize,
    /// 待查的重力与支撑格数之和。
    pub pending_fall: usize,
}

/// 物理域系统。没有自驱动逻辑，状态只经 [`commit`] 改变。
#[derive(Debug, Default)]
pub struct PhysicsSystem {
    state: PhysicsState,
}

impl PhysicsSystem {
    /// 空系统，时钟从 0 起。
    pub fn new() -> Self {
        Self::default()
    }

    /// 以已有状态构造，例如旧档重建的状态。
    pub fn with_state(state: PhysicsState) -> Self {
        Self { state }
    }

    /// 只读状态。
    pub fn state(&self) -> &PhysicsState {
        &self.state
    }

    /// 可写状态，供宿主在载入区块时登记待查项。
    pub fn state_mut(&mut self) -> &mut PhysicsState {
        &mut self.state
    }
}

impl System for PhysicsSystem {
    type Snapshot = PhysicsSnapshot;

    fn name(&self) -> &'static str {
        PHYSICS_ID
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

    /// 载荷是 [`PhysicsStage`] 的编码，只取其中的状态；回执输出是新修订（`u64` 小端）。
    fn command(&mut self, _now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        let stage = <PhysicsStage as mw_runtime::action::Stage>::decode(payload)?;
        commit(&mut self.state, stage);
        Ok(self.state.rev().to_le_bytes().to_vec())
    }

    fn snapshot(&self) -> PhysicsSnapshot {
        PhysicsSnapshot {
            rev: self.state.rev(),
            now_ms: self.state.now_ms(),
            pending_fluid: self.state.pending_fluid(),
            pending_fall: self.state.pending_gravity() + self.state.pending_support(),
        }
    }

    fn save(&self) -> Vec<u8> {
        codec::encode_v1(&self.state)
    }

    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != self.version() {
            return Err(format!("不支持的物理系统版本 {version}"));
        }
        codec::decode_v1(bytes).map(Self::with_state)
    }
}
