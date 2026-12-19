//! 底座被动生物生命周期：独立于工厂与战斗玩法包的台账、插值与射线检测。

use crate::actors_save::{load_from_store, save_to_store};
use crate::game::VoxelGame;
use crate::saving::Saving;
use mw_runtime::{
    ActorBook, ActorDelta, ActorPose, ActorRecord, ActorSpec, ChunkPos, Handle, NameTable,
    Registry, RegistryBuilder, Residency, StateStore, ACTOR_KIND,
};
use mw_scene::voxel::actors::{
    interpolate_actors, raycast_actors, ActorHit, ActorMotion, ActorRenderInstance,
};
use mw_world::WorldEvent;
use std::collections::BTreeMap;

/// 底座内置的最简被动游走生物种类名称。
pub const WANDERER_KIND: &str = "base:wanderer";
/// 底座内置最简被动生物的占位与移动规格。
pub const WANDERER_SPEC: ActorSpec = ActorSpec {
    half_width_mm: 350,
    height_mm: 1_200,
    speed_mm_s: 1_400,
    residency: Residency::Persistent,
};

fn runtime_chunk(c: mw_world::ChunkPos) -> ChunkPos {
    ChunkPos {
        x: c.x,
        y: c.y,
        z: c.z,
    }
}

fn base_registry() -> Result<(Registry, Handle), String> {
    let mut builder = RegistryBuilder::default();
    builder.kind(ACTOR_KIND);
    builder
        .ids(ACTOR_KIND, [WANDERER_KIND.to_owned()])
        .map_err(|e| format!("登记底座生物种类失败：{e:?}"))?;
    let registry = builder
        .freeze()
        .map_err(|e| format!("冻结底座生物注册表失败：{e:?}"))?;
    let wanderer = registry
        .handle(ACTOR_KIND, WANDERER_KIND)
        .ok_or_else(|| "缺少底座生物种类".to_owned())?;
    Ok((registry, wanderer))
}

fn snapshot_active_poses(book: &ActorBook, out: &mut BTreeMap<u64, ActorPose>) {
    out.clear();
    for rec in book.active() {
        out.insert(rec.id, rec.pose);
    }
}

pub(crate) struct ActorsState {
    registry: Registry,
    wanderer: Handle,
    book: ActorBook,
    specs: BTreeMap<Handle, ActorSpec>,
    prev_poses: BTreeMap<u64, ActorPose>,
    pending_deltas: Vec<ActorDelta>,
    sim_ms: u64,
    rem_us: u64,
    seed: u64,
}

impl ActorsState {
    pub(crate) fn open(seed: i64, saving: Option<&Saving>) -> Result<Self, String> {
        let (registry, wanderer) = base_registry()?;
        let specs = BTreeMap::from([(wanderer, WANDERER_SPEC)]);
        let mut book = ActorBook::new();
        let mut sim_ms = 0;
        if let Some(s) = saving {
            match s.with_store(|store| load_from_store(store, &registry)) {
                Ok((b, t)) => {
                    book = b;
                    sim_ms = t;
                }
                Err(e) => eprintln!("存档里的生物状态读不出：{e}"),
            }
        }
        let mut prev_poses = BTreeMap::new();
        snapshot_active_poses(&book, &mut prev_poses);
        Ok(Self {
            registry,
            wanderer,
            book,
            specs,
            prev_poses,
            pending_deltas: Vec::new(),
            sim_ms,
            rem_us: 0,
            seed: seed as u64,
        })
    }

    pub(crate) fn save(&self, store: &mut dyn StateStore) -> Result<(), String> {
        save_to_store(store, &self.registry, &self.book, self.sim_ms)
    }

    pub(crate) fn spawn_passive(&mut self, pos_mm: [i32; 3], residency: Residency) -> u64 {
        let mut spec = WANDERER_SPEC;
        spec.residency = residency;
        let pose = ActorPose {
            pos_mm,
            vel_mm_s: [0; 3],
            yaw_mdeg: 0,
        };
        let id = self.book.spawn(self.wanderer, spec, pose, self.sim_ms);
        self.prev_poses.insert(id, pose);
        if let Some(rec) = self.book.get(id) {
            self.pending_deltas.push(ActorDelta::Spawned(*rec));
        }
        id
    }

    pub(crate) fn on_world_events(&mut self, events: &[WorldEvent]) {
        for event in events {
            let deltas = match *event {
                WorldEvent::ChunkUnloaded(c) => self.book.unload_chunk(runtime_chunk(c)),
                WorldEvent::ChunkLoaded(c) => self.book.load_chunk(runtime_chunk(c)),
                _ => continue,
            };
            self.track_lifecycle(&deltas);
            self.pending_deltas.extend(deltas);
        }
    }

    pub(crate) fn step_dt(&mut self, dt: f32) -> Vec<ActorDelta> {
        if !dt.is_finite() || dt <= 0.0 {
            return Vec::new();
        }
        let added_us = (f64::from(dt) * 1_000_000.0).round() as u64;
        let total_us = self.rem_us.saturating_add(added_us);
        self.rem_us = total_us % 1_000;
        let dt_ms = total_us / 1_000;
        if dt_ms == 0 {
            return Vec::new();
        }
        self.step_ms(dt_ms)
    }

    pub(crate) fn step_ms(&mut self, dt_ms: u64) -> Vec<ActorDelta> {
        if dt_ms == 0 {
            return Vec::new();
        }
        snapshot_active_poses(&self.book, &mut self.prev_poses);
        let deltas = self
            .book
            .step_passive(self.sim_ms, dt_ms, self.seed, &self.specs);
        self.sim_ms = self.sim_ms.saturating_add(dt_ms);
        self.pending_deltas.extend_from_slice(&deltas);
        deltas
    }

    pub(crate) fn instances(&self, alpha: f32) -> Vec<ActorRenderInstance> {
        let Some(names) = self.registry.names(ACTOR_KIND) else {
            return Vec::new();
        };
        let mut motions = Vec::with_capacity(self.book.len());
        for (&id, &prev) in &self.prev_poses {
            let Some(rec) = self.book.get(id) else {
                continue;
            };
            let Some(spec) = self.specs.get(&rec.kind) else {
                continue;
            };
            let kind_name = names.name(rec.kind).unwrap_or(WANDERER_KIND).to_owned();
            motions.push(ActorMotion {
                id,
                kind_name,
                prev_pos_mm: prev.pos_mm,
                curr_pos_mm: rec.pose.pos_mm,
                prev_yaw_mdeg: prev.yaw_mdeg,
                curr_yaw_mdeg: rec.pose.yaw_mdeg,
                half_width_mm: spec.half_width_mm,
                height_mm: spec.height_mm,
            });
        }
        interpolate_actors(&motions, alpha)
    }

    fn track_lifecycle(&mut self, deltas: &[ActorDelta]) {
        for delta in deltas {
            match *delta {
                ActorDelta::Spawned(rec) => {
                    self.prev_poses.insert(rec.id, rec.pose);
                }
                ActorDelta::Removed { id } => {
                    self.prev_poses.remove(&id);
                }
                ActorDelta::Moved { .. } => {}
            }
        }
    }
}

impl VoxelGame {
    /// 在指定毫米坐标生成一个底座被动生物（[`WANDERER_KIND`]）。
    pub fn spawn_passive_actor(&mut self, pos_mm: [i32; 3], residency: Residency) -> u64 {
        self.actors.spawn_passive(pos_mm, residency)
    }

    /// 在世界坐标（米）生成一个常驻被动生物，给演示和截图用。
    pub fn spawn_wanderer_at(&mut self, pos: [f32; 3]) -> u64 {
        let mm = pos.map(|v| (v * 1000.0) as i32);
        self.spawn_passive_actor(mm, Residency::Persistent)
    }

    /// 按确定性整数毫秒推进全部活跃被动生物，返回产生的增量。
    pub fn step_actors_ms(&mut self, dt_ms: u64) -> Vec<ActorDelta> {
        self.actors.step_ms(dt_ms)
    }

    /// 取回用于渲染与拾取的插值生物实例列表。
    pub fn actor_instances(&self, alpha: f32) -> Vec<ActorRenderInstance> {
        self.actors.instances(alpha)
    }

    /// 对当前活跃生物执行 AABB 射线命中检测。
    pub fn hit_actor(&self, eye: [f32; 3], dir: [f32; 3], reach: f32) -> Option<ActorHit> {
        let instances = self.actor_instances(1.0);
        raycast_actors(eye, dir, reach, &instances)
    }

    /// 查询活跃生物记录。
    pub fn actor_record(&self, id: u64) -> Option<ActorRecord> {
        self.actors.book.get(id).copied()
    }

    /// 活跃生物总数。
    pub fn active_actor_count(&self) -> usize {
        self.actors.book.len()
    }

    /// 停放桶中的持久生物总数。
    pub fn parked_actor_count(&self) -> usize {
        self.actors.book.parked_len()
    }

    /// 当前被动生物模拟时钟（毫秒）。
    pub fn actor_sim_ms(&self) -> u64 {
        self.actors.sim_ms
    }

    /// 取出本周期累计的生物增量，供联机同步或观察者消费。
    pub fn drain_actor_deltas(&mut self) -> Vec<ActorDelta> {
        std::mem::take(&mut self.actors.pending_deltas)
    }

    /// 返回当前 `"actor"` 种类名称表。
    pub fn actor_kind_table(&self) -> &NameTable {
        self.actors
            .registry
            .names(ACTOR_KIND)
            .expect("actor kind table registered")
    }
}
