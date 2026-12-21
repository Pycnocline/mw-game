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
        let factory = &self.industry.shop.factory;
        let mut out = BTreeSet::new();
        for pos in world.loaded() {
            let Some(chunk) = world.chunk(pos) else {
                continue;
            };
            let hit = chunk.palette().iter().copied().any(|id| {
                factory.machines.is_machine(id)
                    || factory.cables.is_cable(id)
                    || factory.power.is_terminal(id)
                    || self.conduits.blocks().get(id).is_some()
                    || is_container(id)
            });
            if hit {
                out.insert(pos);
            }
        }
        out
    }
}
