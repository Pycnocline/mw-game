//! 联机：每个固定步长按地形挪一下生物。牲畜自己走动，脚下空了的生物往下掉；
//! 载具、工程单位和被骑着的坐骑不掉。

use super::Wildlife;
use crate::authority::block_table::reference;
use crate::authority::husbandry::{Round, FENCE, FODDER};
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
    /// 每个固定步长让牲畜走一步，再让悬空的生物下落一段。
    pub(in crate::authority) fn step_falls(&mut self) -> Result<()> {
        let lures = self.fodder_holders();
        let now_ms = self.world.now_ms();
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
        if let Some(husbandry) = self.husbandry.as_mut() {
            let fenced = |p: [i32; 3]| {
                let [x, y, z] = p.map(|v| v.div_euclid(CHUNK_SIZE));
                let chunk = terrain.chunks.get(&ChunkPos::new(x, y, z))?;
                let id = chunk.get(BlockPos::new(p[0], p[1], p[2]).local());
                if names.get(id.0 as usize).is_some_and(|n| n == FENCE) {
                    return Some(Cell {
                        solid: true,
                        liquid: true,
                    });
                }
                cells(p)
            };
            let round = Round {
                lures: &lures,
                now_ms,
                dt_ms: u64::from(self.world.tick_ms()),
            };
            husbandry.graze(&mut self.wildlife, &fenced, round);
        }
        self.wildlife.fall(&cells, drop);
        Ok(())
    }

    /// 手里拿着饲料的在线玩家脚位，毫米。牲畜只在主维度认饲料。
    fn fodder_holders(&self) -> Vec<[i32; 3]> {
        if !self.cur_dim.is_main() {
            return Vec::new();
        }
        let items = self.players.registry();
        self.online_positions()
            .into_iter()
            .filter(|(id, _)| self.dims.current(*id).dim.is_main())
            .filter(|(id, _)| {
                let held = self.players.core(*id).and_then(|c| c.active().held());
                held.is_some_and(|s| items.get(s.item).key == FODDER)
            })
            .map(|(_, feet)| feet.map(|v| (v * 1_000.0) as i32))
            .collect()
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
                let name = self.actors.names().name(r.kind);
                let knocked = r.pose.vel_mm_s[1] != 0
                    || (r.pose.vel_mm_s != [0; 3]
                        && name.is_some_and(|n| n.starts_with("base:mob_")));
                !knocked
                    && !self.riders.values().any(|&id| id == r.id)
                    && !name.is_some_and(|n| still.contains(&n))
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
