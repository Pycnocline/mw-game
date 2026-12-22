//! 单机生物台账的只读视图与渲染插值：查询记录、种类名与规格，给渲染的插值实例。

use crate::actors::{ActorsState, WANDERER_KIND};
use mw_mod_actors::ActorsRead;
use mw_runtime::{ActorRecord, ActorSpec, ChunkPos, Handle, NameTable};
use mw_scene::voxel::actors::{interpolate_actors, ActorMotion, ActorRenderInstance};

impl ActorsState {
    pub(crate) fn record(&self, id: u64) -> Option<ActorRecord> {
        self.domain.book().get(id).copied()
    }
    pub(crate) fn active_len(&self) -> usize {
        self.domain.book().len()
    }
    pub(crate) fn parked_len(&self) -> usize {
        self.domain.book().parked_len()
    }
    pub(crate) fn active_iter(&self) -> impl Iterator<Item = &ActorRecord> {
        self.domain.book().active()
    }
    pub(crate) fn parked_iter(&self) -> impl Iterator<Item = &ActorRecord> {
        self.domain.book().parked()
    }
    pub(crate) fn in_chunk(&self, chunk: ChunkPos) -> Vec<&ActorRecord> {
        self.domain.book().in_chunk(chunk)
    }
    pub(crate) fn spec(&self, kind: Handle) -> Option<ActorSpec> {
        self.domain.specs().get(&kind).copied()
    }
    pub(crate) fn kind_name(&self, handle: Handle) -> Option<&str> {
        self.domain.names().name(handle)
    }
    pub(crate) fn kind_table(&self) -> &NameTable {
        self.domain.names()
    }
    pub(crate) fn sim_ms(&self) -> u64 {
        self.domain.clock_ms()
    }
    pub(crate) fn instances(&self, alpha: f32) -> Vec<ActorRenderInstance> {
        let names = self.domain.names();
        let specs = self.domain.specs();
        let mut motions = Vec::with_capacity(self.domain.book().len());
        for (&id, &prev) in &self.prev_poses {
            let Some(rec) = self.domain.book().get(id) else {
                continue;
            };
            let Some(spec) = specs.get(&rec.kind) else {
                continue;
            };
            let pose = self.glides.shown(id, rec.pose, self.domain.clock_ms());
            let kind_name = names.name(rec.kind).unwrap_or(WANDERER_KIND).to_owned();
            motions.push(ActorMotion {
                id,
                kind_name,
                prev_pos_mm: prev.pos_mm,
                curr_pos_mm: pose.pos_mm,
                prev_yaw_mdeg: prev.yaw_mdeg,
                curr_yaw_mdeg: pose.yaw_mdeg,
                half_width_mm: spec.half_width_mm,
                height_mm: spec.height_mm,
            });
        }
        interpolate_actors(&motions, alpha)
    }
}
