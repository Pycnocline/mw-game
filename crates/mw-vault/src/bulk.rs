//! 单品巨库和单液巨库：控制器上方叠 5×5 的储量块层，整座只放一种东西。
//!
//! 这里只定规模与存储规则；方块摆放、成形层数在 `mw-vault-site`。

use std::collections::BTreeSet;

use crate::media::{Limits, Medium, Store};
use crate::Key;

/// 储量层从控制器向四周各伸几格（层为 5×5）。
pub const RADIUS: i32 = 2;
/// 一层的储量块数。
pub const LAYER_CELLS: u32 = 25;
/// 最多叠几层。
pub const MAX_LAYERS: u32 = 20;
/// 一个储量块的容量：件或毫升。满 20 层合 5000 亿。
pub const CELL_CAPACITY: u64 = 1_000_000_000;

/// 指定层数的上限。
pub fn limits(layers: u32) -> Limits {
    Limits {
        kinds: 1,
        total: u64::from(layers.min(MAX_LAYERS) * LAYER_CELLS) * CELL_CAPACITY,
    }
}

/// 是不是巨库的存储（存储盘的种类上限至少是 4）。
pub fn is_bulk(store: &Store) -> bool {
    store.limits.kinds == 1
}

/// 一座还没有储量层的新巨库。
///
/// 物品巨库在指定物品前什么都不收，指定后优先级最高，同种物品先进这里、最后才取。
/// 流体巨库收第一种流进来的流体，优先级最低，只接存储盘装不下的部分。
pub fn store(medium: Medium) -> Store {
    let store = Store::new(medium, limits(0));
    match medium {
        Medium::Item => store.with_priority(9).with_whitelist([]),
        Medium::Fluid => store.with_priority(-9),
    }
}

/// 指定物品巨库收哪一种，`None` 为取消指定。库里还有东西时换不了，返回 `false`。
pub fn lock(store: &mut Store, key: Option<Key>) -> bool {
    if !is_bulk(store) || store.medium != Medium::Item {
        return false;
    }
    let next: BTreeSet<Key> = key.into_iter().collect();
    if store.used() > 0 && store.whitelist.as_ref() != Some(&next) {
        return false;
    }
    // 换了指定就关掉超量销毁，免得误删新的那一种。
    if store.whitelist.as_ref() != Some(&next) {
        store.void_overflow = false;
    }
    store.whitelist = Some(next);
    true
}

/// 开关超量销毁。只有已指定物品的物品巨库能开，否则返回 `false`。
pub fn set_void(store: &mut Store, on: bool) -> bool {
    if !is_bulk(store) || store.medium != Medium::Item || (on && locked(store).is_none()) {
        return false;
    }
    store.void_overflow = on;
    true
}

/// 物品巨库当前指定的物品。
pub fn locked(store: &Store) -> Option<Key> {
    store.whitelist.as_ref()?.iter().next().copied()
}
