//! 熔星炉的外环：整机成形就放上一座能走的大环，控制器拆掉就收走。
//!
//! 环心、朝向由控制器的位置和朝向算出。只是缺了几块、暂时不成形时环留着，免得上面盖的东西丢掉。
mod deck;

use super::ring::RingPlan;
use crate::game::VoxelGame;
use mw_mod_structure::{Facing, STAR_FORGE_CORE, STAR_FORGE_ID};
use mw_ring::RingShape;
use mw_space_store::SpaceKey;
use mw_world::{BlockAccess, BlockPos};

/// 转一圈多少秒。中线约每秒 2 格，从静止的登环桥上踏得上去。
const LAP_SECONDS: f64 = 240.0;

/// 一座成形的熔星炉。
#[derive(Clone, Copy)]
struct Forge {
    controller: BlockPos,
    facing: Facing,
}

impl Forge {
    /// 环心就是炉心那格的正中。
    fn center(self) -> [f64; 3] {
        let core = self.controller.offset(self.facing.rotate(STAR_FORGE_CORE));
        [core.x, core.y, core.z].map(|v| f64::from(v) + 0.5)
    }

    /// 蓝图里环轴朝 z，跟着整机转。
    fn heading(self) -> f64 {
        let [x, _, z] = self.facing.rotate([0, 0, 1]);
        f64::from(x).atan2(f64::from(z))
    }
}

impl VoxelGame {
    /// 熔星炉成形或拆掉以后，放上或收走它的环。结构没有变化时不做事。每帧在工厂推进以后调用。
    pub(crate) fn sync_forge_rings(&mut self) {
        if self.remote_life.is_some() {
            return;
        }
        let Some(factory) = self.dim.simulation.state().factory.as_ref() else {
            return;
        };
        let changes = factory.structures.changes();
        if self.dim.spaces.structures_seen == Some(changes) {
            return;
        }
        self.dim.spaces.structures_seen = Some(changes);
        let tracked: Vec<_> = factory.structures.tracked_of(STAR_FORGE_ID).collect();
        let world = self.dim.streamer.world();
        // 控制器所在的区块没载入时不知道还在不在，先留着。
        let gone: Vec<SpaceKey> = (self.dim.spaces.owners.iter())
            .filter(|(_, at)| !tracked.iter().any(|(p, ..)| p == *at))
            .filter(|(_, at)| world.block(**at).is_some())
            .map(|(&key, _)| key)
            .collect();
        gone.into_iter()
            .for_each(|key| self.dim.spaces.remove_ring(key));
        for (controller, facing, formed) in tracked {
            let has = self.dim.spaces.owners.values().any(|at| *at == controller);
            if formed && !has {
                if let Err(e) = self.raise_forge_ring(Forge { controller, facing }) {
                    eprintln!("熔星炉的环放不上：{e}");
                }
            }
        }
    }

    fn raise_forge_ring(&mut self, forge: Forge) -> Result<(), String> {
        let registry = self.registry.clone();
        let key = self.spawn_ring(&RingPlan {
            center: forge.center(),
            heading: forge.heading(),
            lap_seconds: LAP_SECONDS,
            skin: deck::skin(&*registry)?,
        })?;
        let host = &mut self.dim.spaces;
        host.owners.insert(key, forge.controller);
        if let Some(space) = host.spaces.get_mut(key) {
            for (at, block) in deck::fittings(RingShape::standard(), &*registry) {
                space.set(at, block);
            }
            // 画面从头抄一遍，不用逐格补。
            space.take_changes();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_axis_follows_the_facing() {
        for facing in [Facing::North, Facing::East, Facing::South, Facing::West] {
            let forge = Forge {
                controller: BlockPos::new(0, 0, 0),
                facing,
            };
            let turn = mw_motion::Quat::about([0.0, 1.0, 0.0], forge.heading());
            let axis = turn.apply([0.0, 0.0, 1.0]);
            let want = facing.rotate([0, 0, 1]);
            for i in 0..3 {
                assert!((axis[i] - f64::from(want[i])).abs() < 1e-9, "{axis:?}");
            }
        }
    }
}
