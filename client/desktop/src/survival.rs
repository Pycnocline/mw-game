//! 生存与创造。生存里放置消耗手上的物品，拆除把方块变成物品掉进背包，
//! 背包满了就拆不下来；创造里放置不消耗，拆除没有掉落。

use mw_items::{ItemRegistry, ItemStack, PlayerInv};

pub use mw_play::Mode;

/// 创造模式快捷栏里依次摆放的方块物品。
const TABLE: [&str; 9] = [
    "generator",
    "press",
    "assembler",
    "warehouse",
    "cable",
    "pipe",
    "plate",
    "grass",
    "stone",
];

/// 创造模式的初始背包：快捷栏摆满所有能放的方块。
pub fn creative_kit(reg: &ItemRegistry) -> PlayerInv {
    let mut p = PlayerInv::new();
    p.sync(reg);
    for (i, key) in TABLE.iter().enumerate() {
        if let Some(id) = reg.id(key) {
            p.inv.set(i, Some(ItemStack::new(id, 64)));
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_items::builtin;

    #[test]
    fn creative_kit_holds_every_listed_block() {
        let (reg, _) = builtin().unwrap();
        for key in TABLE {
            assert!(reg.id(key).is_some(), "{key} 不在物品表里");
        }
        let p = creative_kit(&reg);
        assert!(p.held().is_some(), "创造快捷栏摆着方块");
    }
}
