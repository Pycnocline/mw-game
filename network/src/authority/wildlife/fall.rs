//! 联机：每个固定步长按地形挪一下生物。牲畜自己走动，脚下空了的生物往下掉；
//! 在轨的矿车、工程单位和被骑着的载具不掉；空船落到水面或地面为止。

use super::Wildlife;
use crate::authority::block_table::reference;
use crate::authority::husbandry::{Round, FENCE, FODDER};
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};
use mw_behavior::{fall, Cell};
use mw_crew::{DRONE_KIND, TRUCK_KIND};
use mw_mod_actors::{ActorsRead, Op as ActorOp};
use mw_runtime::ActorPose;
use mw_sandbox::rail::{BOOSTER_BLOCK, RAIL_BLOCK};
use mw_transport::CART_KIND;
use mw_world::{BlockPos, BlockRegistry, ChunkPos, AIR, CHUNK_SIZE};

impl AuthorityState {
    /// 每个固定步长让牲畜走一步，再让悬空的生物下落一段。
    pub(in crate::authority) fn step_falls(&mut self) -> Result<()> {
        let lures = self.fodder_holders();
        let sim = self.sim_range();
        let now_ms = self.world.now_ms();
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
        // 脚下这格或上一格（下坡段车底低于轨面）有铁轨，矿车就还受轨道约束。
        let railed = |p: [i32; 3]| {
            let [x, y, z] = p.map(|v| v.div_euclid(1_000));
            [y, y + 1].into_iter().any(|y| {
                let [cx, cy, cz] = [x, y, z].map(|v| v.div_euclid(CHUNK_SIZE));
                let chunk = terrain.chunks.get(&ChunkPos::new(cx, cy, cz));
                // 区块没载入时当作还在轨上，原地不动。
                chunk.is_none_or(|c| {
                    let id = c.get(BlockPos::new(x, y, z).local());
                    names
                        .get(id.0 as usize)
                        .is_some_and(|n| n == RAIL_BLOCK || n == BOOSTER_BLOCK)
                })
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
                sim: sim.as_ref(),
            };
            husbandry.graze(&mut self.wildlife, &fenced, round);
        }
        let tick_ms = u64::from(self.world.tick_ms());
        self.wildlife.fall(&cells, &railed, tick_ms, sim.as_ref());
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
    fn fall(
        &mut self,
        cells: &dyn Fn([i32; 3]) -> Option<Cell>,
        railed: &dyn Fn([i32; 3]) -> bool,
        dt_ms: u64,
        sim: Option<&mw_world::sim_range::SimRange>,
    ) {
        let still = [DRONE_KIND, TRUCK_KIND];
        let fallen: Vec<(u64, ActorPose)> = self
            .actors
            .book()
            .active()
            .filter(|r| {
                let c = r.pose.chunk();
                if sim.is_some_and(|range| !range.contains(ChunkPos::new(c.x, c.y, c.z))) {
                    return false;
                }
                let name = self.actors.names().name(r.kind);
                // 敌怪的下落与击退在战斗宿主里一起结算。
                let other = name.is_some_and(|n| {
                    still.contains(&n)
                        || n.starts_with("base:mob_")
                        || (n == CART_KIND && railed(r.pose.pos_mm))
                });
                !other && !self.riders.values().any(|&id| id == r.id)
            })
            .filter_map(|r| {
                let mut next = r.pose;
                let (pos_mm, vy) = fall(cells, next.pos_mm, next.vel_mm_s[1], dt_ms);
                next.pos_mm = pos_mm;
                next.vel_mm_s[1] = vy;
                (next != r.pose).then_some((r.id, next))
            })
            .collect();
        for (id, pose) in fallen {
            self.run_actor_op(ActorOp::SetPose { id, pose });
        }
    }
}
