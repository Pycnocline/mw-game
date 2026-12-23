//! 停稳的载具和站台、载具和载具之间的对接口：每帧看哪些对上了，交给底座按搬运周期送货。
//!
//! 哪两个对得上由 `mw-fleet` 定，送多少由 `mw_mod_containers::dock` 定，与服务端相同。
use crate::base_state::CHESTS_ID;
use crate::game::VoxelGame;
use mw_fleet::Mouth;
use mw_mod_containers::dock::dock;
use mw_world::{BlockAccess, BlockId, BlockRegistry};

/// 这种方块是不是对接口。
pub(super) fn mouth(registry: &dyn BlockRegistry, block: BlockId) -> Option<Mouth> {
    let d = dock(&registry.def(block)?.name)?;
    Some(Mouth {
        toward: d.toward,
        sends: d.sends,
    })
}

impl VoxelGame {
    /// 重新看一遍哪些对接口对上了。没有带口的载具时不花时间。
    pub(super) fn join_docks(&mut self) {
        let host = &self.dim.spaces;
        let ports = &host.works.docks;
        let known = &self.dim.simulation.state().base.docks;
        if self.remote_life.is_some() || ports.is_empty() && known.is_empty() {
            return;
        }
        let Some(yard) = host.yard.as_ref() else {
            return;
        };
        let (world, registry) = (self.dim.streamer.world(), &*self.registry);
        let ports = ports.iter().map(|(&(key, cell), &m)| (key, cell, m));
        let links = yard
            .fleet
            .docked(ports, |at| mouth(registry, world.block(at)?));
        let raw = |p: mw_world::BlockPos| [p.x, p.y, p.z];
        let links: Vec<_> = links.iter().map(|l| (raw(l.0), raw(l.1))).collect();
        if links == *known {
            return;
        }
        if let Some(state) = self.dim.simulation.edit(CHESTS_ID) {
            state.base.docks = links;
        }
    }
}
