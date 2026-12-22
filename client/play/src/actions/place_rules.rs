//! 单机的放置前置条件：取站点宿主里的规则快照；直接写世界的放置路径也走它。

use crate::factory_state::FactoryState;
use crate::game::VoxelGame;
use mw_runtime::action::PlaceGate;
use mw_world::{BlockId, BlockRegistry};

/// 当前放置规则；没装站点宿主时为 `None`，即不设限。
pub(crate) fn rules(factory: Option<&FactoryState>) -> Option<mw_packs::PlaceRules> {
    let sites = factory?.sites.as_ref()?;
    Some(mw_packs::PlaceRules::new(
        sites.snapshot(),
        sites.snapshot(),
    ))
}

impl VoxelGame {
    /// 生存模式下 `block` 现在放不下去的原因。
    pub(crate) fn place_blocked(&mut self, block: BlockId) -> Option<&'static str> {
        let name = self.registry.def(block)?.name.clone();
        let state = self.dim.simulation.edit(mw_mod_machine::MACHINE_ID)?;
        rules(state.factory.as_ref())
            .as_ref()
            .blocked(crate::actions::LOCAL_PLAYER, &name)
    }
}
