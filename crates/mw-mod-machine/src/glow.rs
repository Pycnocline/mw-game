//! 发光变体与本名是同一台机器：方块表里按 [`mw_world::glow`] 命名约定登记的 `_ready`、`_lit` 方块，
//! 在工场的各个登记表里都当本名处理，设备成形与运转时部件换外观不会丢机器里的东西。

use mw_machine::Factory;
use mw_world::glow::{base_name, glow_of};
use mw_world::{BlockId, BlockRegistry};

/// 把方块表里全部发光变体登记为各自本名的别名。本名与两个变体三者都在才算一组。
pub(crate) fn alias_glow_blocks(factory: &mut Factory, blocks: &dyn BlockRegistry) {
    for i in 0..blocks.len() {
        let Some(def) = u32::try_from(i).ok().and_then(|i| blocks.def(BlockId(i))) else {
            continue;
        };
        let base = base_name(&def.name);
        if base == def.name {
            continue;
        }
        if let Some(g) = glow_of(blocks, base) {
            factory.alias_block(g.base, g.ready);
            factory.alias_block(g.base, g.lit);
        }
    }
}
