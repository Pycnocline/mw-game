//! 换算抽屉：同一种东西的小件与大件共用一个总量，单机与服务端共用这一套规则。
//!
//! 柜里只有一个实际格子，按小件计。窗口和玩家操作看到两格：格 0 是小件总量，格 1 是能整件换出的大件。
//! 互换的物品对只取配方表里可逆的 1:9 压缩配方。

use crate::{Chest, Slot};
use mw_items::{ItemId, ItemRegistry, RecipeRegistry};
pub use mw_logistics::drawer_convert::{fit_large, RATIO};
use mw_runtime::action::{Reject, ResKey};
use std::collections::BTreeMap;
use std::sync::Arc;

/// 大件到小件的对照。
pub type Pairs = Arc<BTreeMap<ItemId, ItemId>>;

/// 存档与交接差量里“换算抽屉”的标记位，与每格容量写在同一个字里。
pub const CONVERT_FLAG: u32 = 1 << 31;

/// 一种抽屉柜方块的规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawerSpec {
    /// 格数。
    pub slots: usize,
    /// 每格容量（换算抽屉按小件计）。
    pub cap: u32,
    /// 是否换算抽屉。
    pub converting: bool,
}

/// 加深件物品的标识，写在分片 logistics-drawers。
pub const DEPTH_KIT_ITEM: &str = "drawer_depth_kit";

/// 装一个加深件后的每格容量：多一份基础容量 `base`；已经装满返回 `None`。单机和服务端共用。
pub fn deepen(base: u32, current: u32) -> Option<u32> {
    use mw_logistics::logistics_drawers::MAX_DEPTH_KITS;
    let full = base.saturating_mul(1 + u32::from(MAX_DEPTH_KITS));
    (current < full).then(|| current.saturating_add(base))
}

/// 按稳定方块名取抽屉柜规格；不是抽屉柜返回 `None`。
pub fn drawer_spec(name: &str) -> Option<DrawerSpec> {
    use mw_logistics::logistics_drawers::base_capacity;
    use mw_logistics::logistics_drawers_later::slim_base_capacity;
    let spec = |slots, cap: Option<u32>, converting| {
        cap.map(|cap| DrawerSpec {
            slots,
            cap,
            converting,
        })
    };
    match name.strip_prefix("base:")? {
        "drawer_1" => spec(1, base_capacity(1), false),
        "drawer_2" => spec(2, base_capacity(2), false),
        "drawer_4" => spec(4, base_capacity(4), false),
        "drawer_slim_2" => spec(2, slim_base_capacity(2), false),
        "drawer_slim_4" => spec(4, slim_base_capacity(4), false),
        "drawer_convert" => spec(1, Some(2_304), true),
        _ => None,
    }
}

/// 从配方表里找出全部可逆的 1:9 物品对。
pub fn pairs(recipes: &RecipeRegistry) -> Pairs {
    let single = |r: &mw_items::Recipe| match r.ingredients()[..] {
        [one] => Some((one.item, one.count)),
        _ => None,
    };
    let mut out = BTreeMap::new();
    for pack in recipes.all() {
        let Some((small, RATIO)) = single(pack) else {
            continue;
        };
        let large = pack.output.item;
        let reversible = pack.output.count == 1
            && recipes.all().iter().any(|r| {
                single(r) == Some((large, 1)) && r.output.item == small && r.output.count == RATIO
            });
        if reversible {
            out.insert(large, small);
        }
    }
    Arc::new(out)
}

/// 换算规则在稳定物品键上的视图。
#[derive(Clone, Copy)]
pub(crate) struct Conv<'a> {
    pub(crate) items: &'a ItemRegistry,
    pub(crate) pairs: &'a Pairs,
}

impl Conv<'_> {
    /// 大件对应的小件键；带附加数据或不是大件时为 `None`。
    pub(crate) fn small_of(&self, key: &ResKey) -> Option<ResKey> {
        let id = self.items.id(&key.item).filter(|_| key.data.is_empty())?;
        let small = *self.pairs.get(&id)?;
        Some(ResKey::new(self.items.get(small).key.clone(), Vec::new()))
    }

    fn large_of(&self, key: &ResKey) -> Option<ResKey> {
        let id = self.items.id(&key.item).filter(|_| key.data.is_empty())?;
        let (&large, _) = self.pairs.iter().find(|(_, s)| **s == id)?;
        Some(ResKey::new(self.items.get(large).key.clone(), Vec::new()))
    }

    /// 玩家看到的两格：小件总量与能换出的大件。
    pub(crate) fn view(&self, held: &[Slot]) -> Vec<Slot> {
        let small = held.first().cloned().flatten();
        let large = small.as_ref().and_then(|(k, n)| {
            let n = n / RATIO;
            self.large_of(k).filter(|_| n > 0).map(|k| (k, n))
        });
        vec![small, large]
    }

    /// 把在两格视图上改过的结果折回一个实际格子。
    pub(crate) fn fold(
        &self,
        before: &[Slot],
        after: &[Slot],
        cap: u32,
    ) -> Result<Vec<Slot>, Reject> {
        let held = after[0].clone();
        let next = if after[1] == before[1] {
            match held {
                // 大件放进了小件格：按小件存。
                Some((k, n)) => match self.small_of(&k) {
                    Some(small) => Some((small, n.saturating_mul(RATIO))),
                    None => Some((k, n)),
                },
                None => None,
            }
        } else {
            let count = |s: &Slot| s.as_ref().map_or(0, |s| i64::from(s.1));
            let large = after[1].as_ref().or(before[1].as_ref()).map(|s| &s.0);
            let same = match (&before[1], &after[1]) {
                (Some(a), Some(b)) => a.0 == b.0,
                _ => true,
            };
            let small = large
                .filter(|_| same)
                .and_then(|k| self.small_of(k))
                .ok_or(Reject::Invalid("这一格只收对应的储块"))?;
            let have = match &held {
                None => 0,
                Some((k, n)) if *k == small => i64::from(*n),
                Some(_) => return Err(Reject::Invalid("换算抽屉里装着别的东西")),
            };
            let total = have + (count(&after[1]) - count(&before[1])) * i64::from(RATIO);
            let total = u32::try_from(total).map_err(|_| Reject::Invalid("数量超过柜内数量"))?;
            (total > 0).then_some((small, total))
        };
        if let Some((k, n)) = &next {
            let was = before[0].as_ref().filter(|b| b.0 == *k).map_or(0, |b| b.1);
            let top = if self.items.id(&k.item).is_some() {
                cap
            } else {
                0
            };
            if *n > top && *n > was {
                return Err(Reject::NoSpace {
                    key: k.clone(),
                    short: *n - top.max(was),
                });
            }
        }
        Ok(vec![next])
    }
}

/// 玩家看到的格子：换算抽屉是两格视图，其他容器就是实际格子。
pub fn shown(chest: &Chest, pairs: Option<&Pairs>) -> Vec<Slot> {
    match pairs.filter(|_| chest.converting()) {
        Some(pairs) => Conv {
            items: chest.items(),
            pairs,
        }
        .view(&chest.keyed()),
        None => chest.keyed(),
    }
}

/// 视图里第 `slot` 格的容量覆盖值；大件格按整件计。
pub fn shown_cap(chest: &Chest, slot: usize) -> Option<u32> {
    let cap = chest.slot_cap();
    if chest.converting() && slot == 1 {
        return cap.map(|c| c / RATIO);
    }
    cap
}

/// 光标里拿着 `key` 点第 `slot` 格时实际应操作的格：大件归大件格，小件归小件格。
pub fn route_slot(chest: &Chest, pairs: Option<&Pairs>, slot: usize, key: &ResKey) -> usize {
    let Some(pairs) = pairs.filter(|_| chest.converting() && slot < 2) else {
        return slot;
    };
    let conv = Conv {
        items: chest.items(),
        pairs,
    };
    if conv.small_of(key).is_some() {
        1
    } else if conv.large_of(key).is_some() {
        0
    } else {
        slot
    }
}

/// 换算抽屉还能整件收下几个大件；不是换算抽屉或 `key` 不是大件时为 `None`。
pub fn large_room(chest: &Chest, pairs: Option<&Pairs>, key: &ResKey) -> Option<u32> {
    let pairs = pairs.filter(|_| chest.converting())?;
    let conv = Conv {
        items: chest.items(),
        pairs,
    };
    let small = conv.small_of(key)?;
    let have = match chest.keyed().into_iter().next().flatten() {
        None => 0,
        Some((k, n)) if k == small => n,
        Some(_) => return Some(0),
    };
    Some(fit_large(have, chest.slot_cap()?, u32::MAX))
}
