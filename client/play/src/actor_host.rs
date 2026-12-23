//! 玩法包访问底座生物台账的薄包装，隔离内部注册表与插值状态。

use crate::actors::ActorsState;
use mw_runtime::{ActorDelta, ActorPose, ActorRecord, ChunkPos, Handle, Residency};

/// 玩法包在帧推进或交互回调中借用的生物操作句柄。
pub struct ActorHost<'a> {
    state: &'a mut ActorsState,
}

impl<'a> ActorHost<'a> {
    pub(crate) fn new(state: &'a mut ActorsState) -> Self {
        Self { state }
    }

    /// 按已登记的种类名称生成生物；未登记该种类时返回 `None`。
    pub fn spawn_kind(
        &mut self,
        kind: &str,
        pos_mm: [i32; 3],
        residency: Option<Residency>,
    ) -> Option<u64> {
        self.state.spawn_kind(kind, pos_mm, residency)
    }

    /// 生物 `id` 打了人，画面上前扑一下。
    pub fn strike(&mut self, id: u64) {
        self.state.motions.strike(id);
    }

    /// 生物 `id` 受到伤害，触发全身乘色变红并记下受击表现事件。
    pub fn hurt(&mut self, id: u64) {
        let pos = self
            .state
            .record(id)
            .map(|r| r.pose.pos_mm.map(|v| v as f32 / 1_000.0));
        self.state.motions.hurt(id, pos);
    }

    /// 移除指定编号的活跃生物（卸载/离开），不播放死亡动画。
    pub fn remove(&mut self, id: u64) -> Option<ActorRecord> {
        self.state.remove_actor(id)
    }

    /// 击杀并移除指定编号的活跃生物，启动 1.0 s 死亡倒地残影与红闪。
    pub fn kill(&mut self, id: u64) -> Option<ActorRecord> {
        self.state.kill_actor(id)
    }

    /// 直接更新活跃生物的位姿并同步跨区块索引；发生变更时返回移动增量。
    /// 台账立刻生效，画面用一个敌怪步长（50 毫秒）平滑跟上；一次挪很远时直接出现在新位置。
    pub fn set_pose(&mut self, id: u64, pose: ActorPose) -> Option<ActorDelta> {
        self.state.glide_actor(id, pose)
    }

    /// 设置活跃生物下一次被动转向时刻（设为 `u64::MAX` 可暂停被动游走）。
    pub fn set_next_turn_ms(&mut self, id: u64, next_turn_ms: u64) -> bool {
        self.state.set_actor_next_turn_ms(id, next_turn_ms)
    }

    /// 查询活跃生物记录。
    pub fn record(&self, id: u64) -> Option<ActorRecord> {
        self.state.record(id)
    }

    /// 按编号升序遍历全部活跃生物。
    pub fn active(&self) -> impl Iterator<Item = &ActorRecord> {
        self.state.active_iter()
    }

    /// 遍历停放桶中的全部持久生物记录。
    pub fn parked(&self) -> impl Iterator<Item = &ActorRecord> {
        self.state.parked_iter()
    }

    /// 按编号升序返回指定区块内的活跃生物记录。
    pub fn in_chunk(&self, chunk: ChunkPos) -> Vec<&ActorRecord> {
        self.state.in_chunk(chunk)
    }

    /// 反查种类句柄对应的名称。
    pub fn kind_name(&self, handle: Handle) -> Option<&str> {
        self.state.kind_name(handle)
    }

    /// 最近一轮区块事件与被动推进产生的生物增量。
    pub fn last_deltas(&self) -> &[ActorDelta] {
        self.state.last_deltas()
    }

    /// 当前生物模拟时钟（毫秒）。
    pub fn sim_ms(&self) -> u64 {
        self.state.sim_ms()
    }
}
