//! 熔星炉的外环：整机成形就放上一座能走的大环，控制器拆掉、上面又没有玩家盖的
//! 东西时收走。
//!
//! 环心、朝向由控制器的位置和朝向算出。只是缺了几块、暂时不成形时环留着，免得上面盖的东西丢掉。
use super::SpaceHost;
use crate::game::VoxelGame;
use mw_forge_ring::{furnish, Forge, Owner};
use mw_mod_structure::STAR_FORGE_ID;
use mw_space_store::SpaceKey;
use mw_world::{BlockAccess, BlockPos};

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
            self.dim.spaces.drop_orphans();
            return;
        }
        self.dim.spaces.structures_seen = Some(changes);
        let tracked: Vec<_> = factory.structures.tracked_of(STAR_FORGE_ID).collect();
        let world = self.dim.streamer.world();
        // 控制器所在的区块没载入时不知道还在不在，先留着。
        let known = |at: BlockPos| world.block(at).is_some();
        let owners = &mut self.dim.spaces.owners;
        for owner in owners.values_mut() {
            owner.check(&tracked, known);
        }
        let orphans: Vec<SpaceKey> = (owners.iter())
            .filter(|(_, o)| !tracked.iter().any(|(p, ..)| *p == o.controller))
            .filter(|(_, o)| known(o.controller))
            .map(|(&key, _)| key)
            .collect();
        self.dim.spaces.orphans.set(orphans);
        self.dim.spaces.drop_orphans();
        for (controller, facing, formed) in tracked {
            let forge = Forge { controller, facing };
            let mut owned = self.dim.spaces.owners.iter();
            let done = match owned.find(|(_, o)| o.controller == controller) {
                _ if !formed => Ok(()),
                // 换了朝向重搭：留下来的环跟着转过去。
                Some((&key, _)) if self.dim.spaces.rings.get(&key) != Some(&forge.ring()) => {
                    self.dim.spaces.attach(key, forge.ring())
                }
                Some(_) => Ok(()),
                None => self.raise_forge_ring(forge),
            };
            if let Err(e) = done {
                eprintln!("熔星炉的环放不上：{e}");
            }
        }
    }

    fn raise_forge_ring(&mut self, forge: Forge) -> Result<(), String> {
        let registry = self.registry.clone();
        let host = &mut self.dim.spaces;
        let key = host.raise(forge.ring(), |space| furnish(space, &*registry))?;
        host.owners.insert(key, Owner::new(forge.controller));
        Ok(())
    }
}

impl SpaceHost {
    fn drop_orphans(&mut self) {
        let Some(registry) = self.registry.clone() else {
            return;
        };
        let riding = self.rider.current();
        let due = self
            .orphans
            .take_due(&self.spaces, &*registry, |key| riding == Some(key));
        due.into_iter().for_each(|key| self.remove_ring(key));
    }
}
