//! 自动搬运看到的熔炉：放进来的东西按能不能烧炼进原料格或燃料格，取只从成品格取。
//! 带附加数据的物品不取。熔炉本体由宿主经 [`FurnaceSlots`] 提供。

use crate::{fuel_burn_ms, FURNACE_FUEL_SLOT, FURNACE_OUTPUT_SLOT};
use mw_items::{ItemId, ItemRegistry, ItemStack, RecipeRegistry};
use mw_logistics::client::Shared;
use mw_logistics::{store::ItemStore, Stack};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};

/// 一座熔炉的槽位。长度为 0 表示这座熔炉此刻不可用。
pub trait FurnaceSlots: Send + Sync {
    /// 按格序读出全部槽位。
    fn read(&self) -> Vec<Option<ItemStack>>;
    /// 写一格。
    fn write(&mut self, slot: usize, stack: Option<ItemStack>);
}

/// 放入规则，开服时按物品表和配方表算好：燃料先进燃料格，能烧炼的进原料格。
/// 两样都是的（煤、原木）燃料格放不下了才进原料格。
pub struct FurnaceRules {
    /// 能放进熔炉的物品：能否烧炼、能否当燃料、单格上限。
    takes: BTreeMap<u32, (bool, bool, u32)>,
}

impl FurnaceRules {
    /// 原料取自配方表里熔炉的配料，燃料取自燃料时长表。
    pub fn new(items: &ItemRegistry, recipes: &RecipeRegistry) -> Self {
        let smeltable: BTreeSet<ItemId> = recipes
            .all()
            .iter()
            .filter(|r| r.station == "furnace")
            .flat_map(|r| r.ingredients())
            .map(|s| s.item)
            .collect();
        let takes = items
            .ids()
            .filter_map(|id| {
                let raw = smeltable.contains(&id);
                let fuel = fuel_burn_ms(&items.get(id).key).is_some();
                (raw || fuel).then(|| (id.0, (raw, fuel, items.max_stack(id))))
            })
            .collect();
        Self { takes }
    }
}

/// 按熔炉规则取放的物品库。
pub struct FurnacePort<S> {
    slots: S,
    rules: Arc<FurnaceRules>,
}

impl<S: FurnaceSlots> FurnacePort<S> {
    /// 装进管网和控制器通用的共享句柄。
    pub fn into_shared(self) -> Shared<dyn ItemStore>
    where
        S: 'static,
    {
        Arc::new(RwLock::new(self))
    }

    /// 包住一座熔炉。
    pub fn new(slots: S, rules: Arc<FurnaceRules>) -> Self {
        Self { slots, rules }
    }

    fn output(&self, filter: &dyn Fn(u32) -> bool) -> Option<ItemStack> {
        let stack = *self.slots.read().get(FURNACE_OUTPUT_SLOT as usize)?;
        stack.filter(|s| s.data.is_none() && filter(s.item.0))
    }
}

impl<S: FurnaceSlots> ItemStore for FurnacePort<S> {
    fn give(&mut self, stack: Stack) -> u32 {
        let Some(&(raw, fuel, cap)) = self.rules.takes.get(&stack.item) else {
            return 0;
        };
        let fuel_at = FURNACE_FUEL_SLOT as usize;
        let groups = [
            fuel.then_some(fuel_at..fuel_at + 1),
            raw.then_some(0..fuel_at),
        ];
        let item = ItemStack::new(ItemId(stack.item), 1);
        let slots = self.slots.read();
        let mut left = stack.count;
        // 燃料格在先；同一组里先补同种的格，再用空格。
        for group in groups.into_iter().flatten() {
            for empty in [false, true] {
                for at in group.clone() {
                    let Some(slot) = slots.get(at) else {
                        continue;
                    };
                    let have = match slot {
                        None if empty => 0,
                        Some(s) if !empty && s.same_kind(&item) => s.count,
                        _ => continue,
                    };
                    let n = cap.saturating_sub(have).min(left);
                    if n > 0 {
                        self.slots.write(at, Some(item.with_count(have + n)));
                        left -= n;
                    }
                }
            }
        }
        stack.count - left
    }

    fn take(&mut self, max: u32, filter: &dyn Fn(u32) -> bool) -> Option<Stack> {
        let stack = self.output(filter)?;
        let count = stack.count.min(max);
        if count == 0 {
            return None;
        }
        let left = stack.count - count;
        self.slots.write(
            FURNACE_OUTPUT_SLOT as usize,
            (left > 0).then(|| stack.with_count(left)),
        );
        Some(Stack {
            item: stack.item.0,
            count,
        })
    }

    fn peek(&self, filter: &dyn Fn(u32) -> bool) -> Option<Stack> {
        self.output(filter).map(|s| Stack {
            item: s.item.0,
            count: s.count,
        })
    }

    fn takeable(&self, item: u32) -> Option<u32> {
        Some(self.output(&|i| i == item).map_or(0, |s| s.count))
    }

    fn held(&self, item: u32) -> Option<u32> {
        let slots = self.slots.read();
        let same = slots.iter().flatten().filter(|s| s.item.0 == item);
        Some(same.map(|s| s.count).sum())
    }
}
