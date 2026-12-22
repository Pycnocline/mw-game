//! 熔星炉的外环：整机成形就放上一座能走的大环，控制器拆掉就收走。
//!
//! 环心、朝向由控制器的位置和朝向算出。只是缺了几块、暂时不成形时环留着，免得上面盖的东西丢掉。
use crate::game::VoxelGame;
use mw_forge_ring::{furnish, Forge};
use mw_mod_structure::STAR_FORGE_ID;
use mw_space_store::SpaceKey;
use mw_world::BlockAccess;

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
        let host = &mut self.dim.spaces;
        let key = host.raise(forge.ring(), |space| furnish(space, &*registry))?;
        host.owners.insert(key, forge.controller);
        Ok(())
    }
}
