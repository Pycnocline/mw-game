//! 底座生物台账在 [`VoxelGame`] 上的对外只读与测试辅助接口。

use crate::game::VoxelGame;
use mw_runtime::{ActorDelta, ActorRecord, NameTable, Residency};
use mw_scene::voxel::actors::{raycast_actors, ActorHit, ActorRenderInstance};

impl VoxelGame {
    /// 在指定毫米坐标生成一个底座被动生物（[`crate::WANDERER_KIND`]）。
    pub fn spawn_passive_actor(&mut self, pos_mm: [i32; 3], residency: Residency) -> u64 {
        if self.remote_life.is_some() {
            return u64::MAX;
        }
        self.dim.actors.spawn_passive(pos_mm, residency)
    }

    /// 按已登记的种类名称生成生物；未登记该种类时返回 `None`。
    pub fn spawn_actor_kind(
        &mut self,
        kind: &str,
        pos_mm: [i32; 3],
        residency: Option<Residency>,
    ) -> Option<u64> {
        if self.remote_life.is_some() {
            return None;
        }
        self.dim.actors.spawn_kind(kind, pos_mm, residency)
    }

    /// 在世界坐标（米）生成一个常驻被动生物，给演示和截图用。
    pub fn spawn_wanderer_at(&mut self, pos: [f32; 3]) -> u64 {
        let mm = pos.map(|v| (v * 1000.0) as i32);
        self.spawn_passive_actor(mm, Residency::Persistent)
    }

    /// 按确定性整数毫秒推进全部活跃被动生物，返回产生的增量。
    pub fn step_actors_ms(&mut self, dt_ms: u64) -> Vec<ActorDelta> {
        if self.remote_life.is_some() {
            return vec![];
        }
        self.dim.actors.step_ms(dt_ms)
    }

    /// 取回用于渲染与拾取的插值生物实例列表。
    pub fn actor_instances(&self, alpha: f32) -> Vec<ActorRenderInstance> {
        if let Some(state) = &self.remote_life {
            let mut all = state.instances(alpha);
            self.place_ridden_boat(&mut all);
            return all;
        }
        self.dim.actors.instances(alpha)
    }

    /// 对当前活跃生物执行 AABB 射线命中检测。
    pub fn hit_actor(&self, eye: [f32; 3], dir: [f32; 3], reach: f32) -> Option<ActorHit> {
        let mut instances = self.actor_instances(1.0);
        // 坐着的那条船不挡自己的准星。
        instances.retain(|a| Some(a.id) != self.riding());
        raycast_actors(eye, dir, reach, &instances)
    }

    /// 查询活跃生物记录。
    pub fn actor_record(&self, id: u64) -> Option<ActorRecord> {
        if let Some(state) = &self.remote_life {
            return state.records.get(&id).copied();
        }
        self.dim.actors.record(id)
    }

    /// 活跃生物总数。
    pub fn active_actor_count(&self) -> usize {
        if let Some(state) = &self.remote_life {
            return state.records.len();
        }
        self.dim.actors.active_len()
    }

    /// 停放桶中的持久生物总数。
    pub fn parked_actor_count(&self) -> usize {
        self.dim.actors.parked_len()
    }

    /// 当前被动生物模拟时钟（毫秒）。
    pub fn actor_sim_ms(&self) -> u64 {
        if self.remote_life.is_some() {
            return self.env.env.sim_ms();
        }
        self.dim.actors.sim_ms()
    }

    /// 开关生物增量的累积，默认关闭，避免无人消费时内存增长。
    /// 同步方或观察者须先开启，并按自己的节奏调用 [`Self::drain_actor_deltas`]；关闭时会丢弃已积的增量。
    pub fn set_actor_delta_capture(&mut self, on: bool) {
        self.dim.actors.set_capture_deltas(on);
    }

    /// 取出开启累积后产生的生物增量，供联机同步或观察者消费；未开启累积时恒为空。
    pub fn drain_actor_deltas(&mut self) -> Vec<ActorDelta> {
        self.dim.actors.drain_pending()
    }

    /// 返回当前 `"actor"` 种类名称表。
    pub fn actor_kind_table(&self) -> &NameTable {
        self.dim.actors.kind_table()
    }
}
