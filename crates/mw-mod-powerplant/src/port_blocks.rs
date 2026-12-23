//! 哪个方块是哪种口或部件。

use crate::ports::Role;
use mw_world::{BlockId, BlockRegistry};
use std::collections::BTreeMap;

/// 口方块的登记编号表。方块表里没有的当作没有。
#[derive(Clone, Default)]
pub struct PortBlocks(BTreeMap<BlockId, Role>);

impl PortBlocks {
    /// 按当前世界的登记表解析全部口方块。
    pub fn new(blocks: &dyn BlockRegistry) -> Self {
        use mw_structure::power_plants as p;
        let mut map = BTreeMap::new();
        let mut put = |name: &str, role: Role| {
            if let Some(id) = blocks.lookup(name) {
                map.insert(id, role);
            }
        };
        for t in 1..=7u8 {
            put(&format!("{}_t{t}", p::ENERGY_PORT_PREFIX), Role::Power(t));
        }
        put(p::ITEM_IN_BLOCK, Role::ItemIn);
        put(p::ITEM_OUT_BLOCK, Role::ItemOut);
        for name in p::tiers(p::FLUID_IN_PREFIX) {
            put(&name, Role::FluidIn);
        }
        for name in p::tiers(p::FLUID_OUT_PREFIX) {
            put(&name, Role::FluidOut);
        }
        put(p::INLET_BLOCK, Role::SteamIn);
        put(p::OUTLET_BLOCK, Role::Condensate);
        put(p::VALVE_BLOCK, Role::Valve);
        put(p::COOLANT_BLOCK, Role::Coolant);
        put(p::BOOSTER_BLOCK, Role::Booster);
        put(p::WASTE_BLOCK, Role::Waste);
        put(p::FUEL_PORT_BLOCK, Role::FusionFuel);
        put(p::PLASMA_PORT_BLOCK, Role::Plasma);
        put(p::STEAM_PORT_BLOCK, Role::SteamOut);
        for part in p::PLANT_PARTS {
            put(part.block(), Role::Part(part));
        }
        Self(map)
    }

    /// 方块对应的口角色。
    pub fn role(&self, block: BlockId) -> Option<Role> {
        self.0.get(&block).copied()
    }
}
