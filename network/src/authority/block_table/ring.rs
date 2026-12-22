//! 大环上的方块规则。环上没有机器运转，玩法包的方块在那里只是摆设，挖放不必经过它们的宿主，
//! 所以按本局完整的方块表给规格；主世界里仍以 [`BlockTable::spec`] 为准。
use super::BlockTable;
use mw_items::ItemRegistry;
use mw_mod_terrain::{break_spec_from, BreakSpec};
use mw_world::{BlockId, BlockRegistry, Registry};

/// 按编号索引，没填过时为空。
#[derive(Default)]
pub(super) struct RingRules {
    specs: Vec<Option<BreakSpec>>,
    takes: Vec<bool>,
}

impl BlockTable {
    /// 按本局的方块表填好环上的规则。
    pub(in crate::authority) fn learn_ring(&mut self, registry: &Registry, items: &ItemRegistry) {
        let ids = self.names.iter().map(|name| registry.lookup(name));
        let ids: Vec<_> = ids.collect();
        let drop = |name: &str| mw_sandbox::mapping::drop_for_block(items, name);
        self.ring = RingRules {
            specs: (ids.iter())
                .map(|id| break_spec_from(registry, (*id)?, drop))
                .collect(),
            takes: (ids.iter())
                .map(|id| id.is_some_and(|id| mw_forge_ring::takes(registry, id)))
                .collect(),
        };
    }

    /// 环上的 `block` 怎么挖。
    pub(in crate::authority) fn ring_spec(&self, block: BlockId) -> Option<BreakSpec> {
        let known = self.ring.specs.get(block.0 as usize).cloned().flatten();
        self.spec(block).or(known)
    }

    /// `block` 能不能放在环上。
    pub(in crate::authority) fn ring_takes(&self, block: BlockId) -> bool {
        let known = self.ring.takes.get(block.0 as usize);
        known.copied().unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::BlockDef;

    #[test]
    fn pack_blocks_can_be_dug_on_the_ring_only() {
        let names = ["base:air", "base:stone", "pack:panel", "pack:press"].map(String::from);
        let mut registry = Registry::new();
        for name in &names[1..] {
            let mut def = BlockDef::solid(name, 1);
            def.usable = name.ends_with("press");
            registry.register(def).unwrap();
        }
        let items = mw_sandbox::builtin().unwrap().0;
        let mut table = BlockTable::build(&names, &items).unwrap();
        let [stone, panel, press] = [1, 2, 3].map(BlockId);
        assert!(table.ring_spec(stone).is_some() && table.ring_spec(panel).is_none());
        table.learn_ring(&registry, &items);
        assert!(table.spec(panel).is_none(), "主世界的规则不变");
        assert!(table.ring_spec(panel).is_some());
        assert!(table.ring_takes(stone) && table.ring_takes(panel));
        assert!(!table.ring_takes(press));
    }
}
