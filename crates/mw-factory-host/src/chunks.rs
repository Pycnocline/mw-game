//! 工厂占用的区块：开服时要先登记为常驻，工厂才不会因为没人走近而停转或与崩溃重放对不上账。

use crate::FactoryState;
use mw_world::{BlockId, ChunkPos, World};
use std::collections::BTreeSet;

impl FactoryState {
    /// 世界里含有工厂方块（机器、电缆与供电端子、管线标签格、箱子与储罐）的区块。
    ///
    /// 只看区块调色板，不逐格扫描，所以便宜；`is_container` 回答箱子与储罐型号，
    /// 箱子由宿主持有，不在工厂状态里。
    pub fn factory_chunks(
        &self,
        world: &World,
        is_container: &dyn Fn(BlockId) -> bool,
    ) -> BTreeSet<ChunkPos> {
        let mut out = BTreeSet::new();
        for pos in world.loaded() {
            let Some(chunk) = world.chunk(pos) else {
                continue;
            };
            if self.chunk_has_factory(chunk, is_container) {
                out.insert(pos);
            }
        }
        out
    }

    /// 这个区块的调色板里有没有工厂方块（机器、线缆、电网端子、管线或箱子储罐型号）。
    /// 开服时扫描存档里的区块也用它，不必先载入世界。
    pub fn chunk_has_factory(
        &self,
        chunk: &mw_world::Chunk,
        is_container: &dyn Fn(BlockId) -> bool,
    ) -> bool {
        let factory = &self.industry.shop.factory;
        chunk.palette().iter().copied().any(|id| {
            factory.machines.is_machine(id)
                || factory.cables.is_cable(id)
                || factory.cables.is_drive_part(id)
                || self.industry.conveyor.is_block(id)
                || factory.power.is_terminal(id)
                || factory.power.is_controller(id)
                || self.industry.controllers.owns(id)
                || self.conduits.blocks().get(id).is_some()
                || self.frequencies.is_chest(id)
                || self.vault_towers.is_part(id)
                || is_container(id)
        })
    }
}
