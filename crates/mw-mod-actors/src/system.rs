//! 运行时系统 `base:actors`：持有生物状态，经 `command_as` 提交差量，下一刻发出事件。

use crate::save::{load_combined, save_combined};
use crate::{commit, ActorEvent, ActorsStage, ActorsState, ACTORS_ID};
use mw_runtime::action::Stage as _;
use mw_runtime::Coord;
use mw_runtime::{Context, System, Wake};

/// 单个活跃生物的只读发布切片。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActorSlice {
    /// 实体编号。
    pub id: u64,
    /// 种类槽位，对应 [`ActorsSnapshot::kinds`]。
    pub kind: u32,
    /// 位置（毫米）。
    pub pos_mm: [Coord; 3],
    /// 线速度（毫米/秒）。
    pub vel_mm_s: [i32; 3],
    /// 朝向（毫度）。
    pub yaw_mdeg: i32,
}

/// 可跨线程读取的只读快照，供联机发布方使用。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ActorsSnapshot {
    /// 域修订。
    pub rev: u64,
    /// 已推进到的游戏毫秒。
    pub clock_ms: u64,
    /// 种类名称，下标即槽位。
    pub kinds: Vec<String>,
    /// 活跃实体，按编号升序。
    pub actors: Vec<ActorSlice>,
    /// 停放桶内的实体数。
    pub parked: usize,
}

/// 生物域系统。没有自驱动逻辑，状态只经 [`commit`] 改变。
pub struct ActorsSystem {
    state: ActorsState,
}

impl ActorsSystem {
    /// 以状态构造。
    pub fn new(state: ActorsState) -> Self {
        Self { state }
    }

    /// 只读状态。
    pub fn state(&self) -> &ActorsState {
        &self.state
    }

    /// 可写状态，仅供宿主在装配与读档时使用。
    pub fn state_mut(&mut self) -> &mut ActorsState {
        &mut self.state
    }
}

impl System for ActorsSystem {
    type Snapshot = ActorsSnapshot;

    fn name(&self) -> &'static str {
        ACTORS_ID
    }

    fn first_wake(&self) -> Wake {
        Wake::Idle
    }

    /// 发出上次提交入队的事件。
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let evs = self.state.take_events();
        if !evs.is_empty() {
            ctx.changed();
        }
        evs.into_iter().for_each(|e: ActorEvent| ctx.emit(e));
        Wake::Idle
    }

    /// 载荷是 [`ActorsStage`] 的编码。回执是 `u64` 新域修订，小端。
    fn command_as(
        &mut self,
        _player: u64,
        _now_ms: u64,
        payload: &[u8],
    ) -> Result<Vec<u8>, String> {
        let stage = <ActorsStage as mw_runtime::action::Stage>::decode(payload)?;
        if stage.is_empty() {
            return Err("空差量".into());
        }
        commit(&mut self.state, stage);
        Ok(self.state.rev.to_le_bytes().to_vec())
    }

    fn wake_after_command(&self, _now_ms: u64) -> Option<Wake> {
        (self.state.pending_events() > 0).then_some(Wake::EveryTick)
    }

    fn snapshot(&self) -> ActorsSnapshot {
        let s = &self.state;
        ActorsSnapshot {
            rev: s.rev,
            clock_ms: s.clock_ms,
            kinds: s.names.names().to_vec(),
            actors: s
                .book
                .active()
                .map(|r| ActorSlice {
                    id: r.id,
                    kind: r.kind.0,
                    pos_mm: r.pose.pos_mm,
                    vel_mm_s: r.pose.vel_mm_s,
                    yaw_mdeg: r.pose.yaw_mdeg,
                })
                .collect(),
            parked: s.book.parked_len(),
        }
    }

    fn save(&self) -> Vec<u8> {
        save_combined(&self.state)
    }

    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != self.version() {
            return Err(format!("不支持的生物系统版本 {version}"));
        }
        load_combined(&self.state, bytes).map(Self::new)
    }
}
