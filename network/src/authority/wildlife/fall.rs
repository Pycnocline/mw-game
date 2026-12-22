//! 联机：脚下空了的生物往下掉。载具、工程单位和被骑着的坐骑不在其列。

use super::Wildlife;
use crate::authority::block_table::reference;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};
use mw_behavior::{fall, Cell, FALL_MM_PER_S};
use mw_crew::{DRONE_KIND, TRUCK_KIND};
use mw_mod_actors::{ActorsRead, Op as ActorOp};
use mw_runtime::ActorPose;
use mw_transport::{BOAT_KIND, CART_KIND};
use mw_world::{BlockPos, BlockRegistry, ChunkPos, AIR, CHUNK_SIZE};

impl AuthorityState {
    /// 每个固定步长让悬空的生物下落一段。
    pub(in crate::authority) fn step_falls(&mut self) -> Result<()> {
        let drop = FALL_MM_PER_S * i64::from(self.world.tick_ms()) / 1_000;
        let (_, terrain) = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("terrain unavailable")?;
        let reference = reference()?;
        let names = &self.block_names;
        let cells = |p: [i32; 3]| {
            let [x, y, z] = p.map(|v| v.div_euclid(CHUNK_SIZE));
            let chunk = terrain.chunks.get(&ChunkPos::new(x, y, z))?;
            let id = chunk.get(BlockPos::new(p[0], p[1], p[2]).local());
            let found = names.get(id.0 as usize).and_then(|n| reference.lookup(n));
            // 参考表里没有的名称按实心处理，与敌怪的地面读数一致。
            Some(Cell {
                solid: id != AIR && found.is_none_or(|b| reference.is_solid(b)),
                liquid: found.is_some_and(|b| reference.is_liquid(b)),
            })
        };
        self.wildlife.fall(&cells, drop);
        Ok(())
    }
}

impl Wildlife {
    fn fall(&mut self, cells: &dyn Fn([i32; 3]) -> Option<Cell>, drop: i64) {
        let still = [BOAT_KIND, CART_KIND, DRONE_KIND, TRUCK_KIND];
        let fallen: Vec<(u64, ActorPose)> = self
            .actors
            .book()
            .active()
            .filter(|r| {
                !self.riders.values().any(|&id| id == r.id)
                    && !self
                        .actors
                        .names()
                        .name(r.kind)
                        .is_some_and(|n| still.contains(&n))
            })
            .filter_map(|r| {
                let pos_mm = fall(cells, r.pose.pos_mm, drop);
                (pos_mm != r.pose.pos_mm).then_some((r.id, ActorPose { pos_mm, ..r.pose }))
            })
            .collect();
        for (id, pose) in fallen {
            self.run_actor_op(ActorOp::SetPose { id, pose });
        }
    }
}
