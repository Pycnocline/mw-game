//! 快捷栏里可放置的方块。名称对应资源包，缺失的名称在建局时报错。

use mw_world::{BlockId, BlockRegistry};
use mw_worldgen::rare_ore::RareOre;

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

/// 晶体网络的两种矿：共振晶矿在中深层，充能共振晶矿更深更稀有。
/// 方块由 `register_vault_blocks` 登记，这里按名称查编号。
pub fn vault_ores(registry: &dyn BlockRegistry) -> Result<Vec<RareOre>, String> {
    let find = |name: &str| {
        registry
            .lookup(name)
            .ok_or_else(|| format!("方块表里没有 {name}"))
    };
    Ok(vec![
        RareOre {
            block: find("base:vault_ore_resonite")?,
            y_min: 8,
            y_max: 44,
            permille: 90,
            radius: 2,
        },
        RareOre {
            block: find("base:vault_ore_resonite_charged")?,
            y_min: 4,
            y_max: 22,
            permille: 25,
            radius: 2,
        },
    ])
}
