//! 方块名到储能塔部件的对照：核心、储能层、稳定器与能量口。

use mw_structure::vault_blueprint::{
    vault_layer_name, vault_port_name, VAULT_CORE, VAULT_MAX_LAYERS, VAULT_PORT_TIERS,
    VAULT_STABILIZER,
};
use mw_world::{BlockId, BlockRegistry};
use std::collections::BTreeMap;

/// 方块表里认得的储能塔部件。
pub struct VaultParts {
    /// 核心方块（控制器）。
    pub core: Option<BlockId>,
    stabilizer: Option<BlockId>,
    layers: BTreeMap<BlockId, u8>,
    ports: BTreeMap<BlockId, u8>,
}

impl VaultParts {
    /// 按方块名解析；缺的方块当作没有。
    pub fn new(blocks: &dyn BlockRegistry) -> Self {
        Self {
            core: blocks.lookup(VAULT_CORE),
            stabilizer: blocks.lookup(VAULT_STABILIZER),
            layers: (1..=VAULT_MAX_LAYERS)
                .filter_map(|n| Some((blocks.lookup(&vault_layer_name(n))?, n)))
                .collect(),
            ports: VAULT_PORT_TIERS
                .filter_map(|t| Some((blocks.lookup(&vault_port_name(t))?, t)))
                .collect(),
        }
    }

    /// 是否任一种塔部件。
    pub fn is_part(&self, b: BlockId) -> bool {
        Some(b) == self.core
            || self.is_stabilizer(b)
            || self.layers.contains_key(&b)
            || self.ports.contains_key(&b)
    }

    /// 储能层方块的层号。
    pub fn layer(&self, b: BlockId) -> Option<u8> {
        self.layers.get(&b).copied()
    }

    /// 是否稳定器。
    pub fn is_stabilizer(&self, b: BlockId) -> bool {
        Some(b) == self.stabilizer
    }

    /// 能量口方块的供电等级。
    pub fn port_tier(&self, b: BlockId) -> Option<u8> {
        self.ports.get(&b).copied()
    }
}
