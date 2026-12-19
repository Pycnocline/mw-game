//! 生存与创造。生存里放置消耗手上的物品，拆除把方块变成物品掉进背包，
//! 背包满了就拆不下来；创造里放置不消耗，拆除没有掉落。

use mw_items::{ItemRegistry, PlayerInv};

pub use mw_play::Mode;

/// 创造模式的初始背包：空的。方块从创造物品栏里取，切换模式不会往背包里塞东西。
pub fn creative_kit(reg: &ItemRegistry) -> PlayerInv {
    let mut p = PlayerInv::new();
    p.sync(reg);
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_play::default_items;

    #[test]
    fn the_creative_bag_starts_empty() {
        let (reg, _) = default_items().unwrap();
        let p = creative_kit(&reg);
        assert!(p.inv.slots().iter().all(Option::is_none));
    }
}
