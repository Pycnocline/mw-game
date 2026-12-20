//! 底座被动生物生命周期：独立于工厂与战斗玩法包的台账、插值与射线检测。

use crate::actors_reg::build_registry;
use crate::actors_save::{load_from_store, save_to_store};
use crate::pack::GameplayPack;
use crate::saving::Saving;
use mw_runtime::{
    ActorBook, ActorDelta, ActorPose, ActorRecord, ActorSpec, ChunkPos, Handle, NameTable, Par,
    Registry, Residency, StateStore, ACTOR_KIND,
};
use mw_scene::voxel::actors::{interpolate_actors, ActorMotion, ActorRenderInstance};
use mw_world::WorldEvent;
use std::collections::BTreeMap;

/// 底座内置的最简被动游走生物种类名称。
pub const WANDERER_KIND: &str = "base:wanderer";
/// 底座内置最简被动生物的默认渲染方块。
pub const WANDERER_TILE_BLOCK: &str = "base:clay";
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
    tile_blocks: BTreeMap<String, String>,
    prev_poses: BTreeMap<u64, ActorPose>,
    pending_deltas: Vec<ActorDelta>,
    capture_deltas: bool,
    last_deltas: Vec<ActorDelta>,
    sim_ms: u64,
    rem_us: u64,
    seed: u64,
}

impl ActorsState {
    pub(crate) fn open(
        seed: i64,
        saving: Option<&Saving>,
        packs: &[Box<dyn GameplayPack>],
        sim_now_ms: u64,
    ) -> Result<Self, String> {
        let built = build_registry(packs)?;
        let (registry, wanderer, specs, tile_blocks) = (
            built.registry,
            built.wanderer,
            built.specs,
            built.tile_blocks,
        );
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
        sim_ms = sim_ms.max(sim_now_ms);
        let mut prev_poses = BTreeMap::new();
        snapshot_active_poses(&book, &mut prev_poses);
        Ok(Self {
            registry,
            wanderer,
            book,
            specs,
            tile_blocks,
            prev_poses,
            pending_deltas: Vec::new(),
            capture_deltas: false,
            last_deltas: Vec::new(),
            sim_ms,
            rem_us: 0,
            seed: seed as u64,
        })
    }

    pub(crate) fn save(&self, store: &mut dyn StateStore) -> Result<(), String> {
        save_to_store(store, &self.registry, &self.book, self.sim_ms)
    }

    pub(crate) fn sync_clock(&mut self, sim_now_ms: u64) {
        if sim_now_ms > self.sim_ms {
            self.sim_ms = sim_now_ms;
        }
    }

    pub(crate) fn tile_block(&self, kind_name: &str) -> Option<&str> {
        self.tile_blocks.get(kind_name).map(String::as_str)
    }

    pub(crate) fn spawn_passive(&mut self, pos_mm: [i32; 3], residency: Residency) -> u64 {
        let mut spec = WANDERER_SPEC;
        spec.residency = residency;
        self.spawn_handle(self.wanderer, spec, pos_mm)
    }

    pub(crate) fn spawn_kind(
        &mut self,
        kind: &str,
        pos_mm: [i32; 3],
        residency: Option<Residency>,
    ) -> Option<u64> {
        let handle = self.registry.handle(ACTOR_KIND, kind)?;
        let mut spec = *self.specs.get(&handle)?;
        if let Some(r) = residency {
            spec.residency = r;
        }
        Some(self.spawn_handle(handle, spec, pos_mm))
    }

    fn spawn_handle(&mut self, kind: Handle, spec: ActorSpec, pos_mm: [i32; 3]) -> u64 {
        let pose = ActorPose {
            pos_mm,
            vel_mm_s: [0; 3],
            yaw_mdeg: 0,
        };
        let id = self.book.spawn(kind, spec, pose, self.sim_ms);
        self.prev_poses.insert(id, pose);
        if let Some(rec) = self.book.get(id) {
            self.push_pending(&[ActorDelta::Spawned(*rec)]);
        }
        id
    }

    pub(crate) fn remove_actor(&mut self, id: u64) -> Option<ActorRecord> {
        let rec = self.book.remove(id)?;
        self.prev_poses.remove(&id);
        self.push_pending(&[ActorDelta::Removed { id }]);
        Some(rec)
    }

    pub(crate) fn set_actor_pose(&mut self, id: u64, pose: ActorPose) -> Option<ActorDelta> {
        let delta = self.book.set_pose(id, pose)?;
        self.push_pending(&[delta]);
        Some(delta)
    }

    pub(crate) fn set_actor_next_turn_ms(&mut self, id: u64, next_turn_ms: u64) -> bool {
        self.book.set_next_turn_ms(id, next_turn_ms)
    }

    pub(crate) fn on_world_events(&mut self, events: &[WorldEvent]) {
        self.last_deltas.clear();
        for event in events {
            let deltas = match *event {
                WorldEvent::ChunkUnloaded(c) => self.book.unload_chunk(runtime_chunk(c)),
                WorldEvent::ChunkLoaded(c) => self.book.load_chunk(runtime_chunk(c)),
                _ => continue,
            };
            self.track_lifecycle(&deltas);
            self.last_deltas.extend_from_slice(&deltas);
            self.push_pending(&deltas);
        }
    }

    pub(crate) fn step_dt(&mut self, dt: f32, par: Par<'_>) -> Vec<ActorDelta> {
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
        let deltas = self.step_ms(dt_ms, par);
        self.last_deltas.extend_from_slice(&deltas);
        deltas
    }

    pub(crate) fn step_ms(&mut self, dt_ms: u64, par: Par<'_>) -> Vec<ActorDelta> {
        if dt_ms == 0 {
            return Vec::new();
        }
        snapshot_active_poses(&self.book, &mut self.prev_poses);
        let deltas = self
            .book
            .step_passive_with(self.sim_ms, dt_ms, self.seed, &self.specs, par);
        self.sim_ms = self.sim_ms.saturating_add(dt_ms);
        self.push_pending(&deltas);
        deltas
    }

    pub(crate) fn record(&self, id: u64) -> Option<ActorRecord> {
        self.book.get(id).copied()
    }
    pub(crate) fn active_len(&self) -> usize {
        self.book.len()
    }
    pub(crate) fn parked_len(&self) -> usize {
        self.book.parked_len()
    }
    pub(crate) fn active_iter(&self) -> impl Iterator<Item = &ActorRecord> {
        self.book.active()
    }
    pub(crate) fn parked_iter(&self) -> impl Iterator<Item = &ActorRecord> {
        self.book.parked()
    }
    pub(crate) fn in_chunk(&self, chunk: ChunkPos) -> Vec<&ActorRecord> {
        self.book.in_chunk(chunk)
    }
    pub(crate) fn kind_name(&self, handle: Handle) -> Option<&str> {
        self.registry.names(ACTOR_KIND)?.name(handle)
    }
    pub(crate) fn kind_table(&self) -> &NameTable {
        self.registry
            .names(ACTOR_KIND)
            .expect("actor kind table registered")
    }
    pub(crate) fn last_deltas(&self) -> &[ActorDelta] {
        &self.last_deltas
    }
    pub(crate) fn sim_ms(&self) -> u64 {
        self.sim_ms
    }
    /// 开关待取增量的累积；默认关闭，由联机同步等消费方显式开启。关闭时丢弃已积的增量。
    pub(crate) fn set_capture_deltas(&mut self, on: bool) {
        self.capture_deltas = on;
        if !on {
            self.pending_deltas.clear();
        }
    }
    fn push_pending(&mut self, deltas: &[ActorDelta]) {
        if self.capture_deltas {
            self.pending_deltas.extend_from_slice(deltas);
        }
    }
    pub(crate) fn drain_pending(&mut self) -> Vec<ActorDelta> {
        std::mem::take(&mut self.pending_deltas)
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
