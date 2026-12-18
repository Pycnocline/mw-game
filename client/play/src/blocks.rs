//! 快捷栏里可放置的方块。名称对应资源包，缺失的名称在建局时报错。

use mw_world::{BlockId, BlockRegistry};
pub use mw_worldgen::rare_ore::vault_ores;

/// 快捷栏九格，按名称登记。
pub const HOTBAR_NAMES: [&str; 9] = [
    "base:stone",
    "base:dirt",
    "base:grass",
    "base:sand",
    "base:log",
    "base:leaves",
    "base:generator",
    "base:press",
    "base:assembler",
];

#[derive(Clone, Debug)]
pub struct Hotbar {
    pub blocks: [BlockId; 9],
}

impl Hotbar {
    pub fn resolve(registry: &dyn BlockRegistry) -> Result<Self, String> {
        let mut blocks = [BlockId(0); 9];
        for (slot, name) in blocks.iter_mut().zip(HOTBAR_NAMES) {
            *slot = registry
                .lookup(name)
                .ok_or_else(|| format!("方块表里没有 {name}"))?;
        }
        Ok(Self { blocks })
    }
}
