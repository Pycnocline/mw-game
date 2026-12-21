//! 给网页离线预演拍工厂快照。只含当前已加载区块里的工厂与箱子。

use crate::chests::Chests;
use crate::game::VoxelGame;
use mw_factory_host::{ChestSource, SourceSlot};
use mw_rehearsal::{block_table, capture, Capture};
use mw_world::BlockPos;

/// 单机的箱子作为快照来源。
struct PlayChests<'a>(&'a Chests);

impl ChestSource for PlayChests<'_> {
    fn slots(&self, [x, y, z]: [i32; 3]) -> Option<Vec<Option<SourceSlot>>> {
        let chest = self.0.chests.get(&BlockPos::new(x, y, z))?;
        let chest = chest.read().unwrap_or_else(|e| e.into_inner());
        Some(
            chest
                .slots()
                .iter()
                .map(|s| {
                    s.map(|s| match s.data {
                        None => SourceSlot::Plain(s.item.0, s.count),
                        Some(_) => SourceSlot::Foreign,
                    })
                })
                .collect(),
        )
    }

    fn slot_cap(&self, [x, y, z]: [i32; 3]) -> Option<u32> {
        let chest = self.0.chests.get(&BlockPos::new(x, y, z))?;
        let cap = chest.read().unwrap_or_else(|e| e.into_inner()).slot_cap();
        cap
    }

    /// 拍快照只读箱子。
    fn write(
        &mut self,
        _: [i32; 3],
        _: usize,
        _: &[(usize, Option<(u32, u32)>)],
    ) -> Vec<(u32, u32)> {
        Vec::new()
    }
}

impl VoxelGame {
    /// 编码好的工厂快照（`mw-rehearsal` 格式）。
    pub fn rehearsal_snapshot(&mut self) -> Result<Vec<u8>, String> {
        let seed = self.seed();
        let world = self.dim.streamer.world();
        let play = self
            .dim
            .simulation
            .edit(mw_mod_machine::MACHINE_ID)
            .ok_or("not_supported")?;
        let factory = play.factory.as_mut().ok_or("not_supported")?;
        let plan = crate::registry_setup::factory_plan(true, false);
        let containers = mw_mod_logistics::site::Containers::new(self.registry.as_ref(), 64);
        let snapshot = capture(Capture {
            state: factory,
            world,
            blocks: &block_table(self.registry.as_ref()),
            is_container: &|id| containers.is_container_block(id),
            plan: &plan,
            seed,
            chests: &PlayChests(&play.base.chests),
        })?;
        Ok(snapshot.encode())
    }
}
