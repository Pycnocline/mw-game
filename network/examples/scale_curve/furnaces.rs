//! 熔炉：`n` 座装满矿石与煤的熔炉逐刻推进，测单机与服务端共用的熔炼规则本身。
//! 服务端平时不逐刻推进，而是在有人查看时一次补算一大段，那条调度不在此处测量。
use super::tick::TICK_MS;
use mw_items::{ItemRegistry, ItemStack, RecipeRegistry};
use mw_mod_containers::{step_furnace, Burn, FURNACE_SLOTS};

/// 一组熔炉。配方与物品取自底座自带的表。
pub struct Furnaces {
    items: ItemRegistry,
    recipes: RecipeRegistry,
    all: Vec<([Option<ItemStack>; FURNACE_SLOTS], Burn)>,
}

impl Furnaces {
    /// 每座放满一组铁矿和一组煤，采样窗口内烧不完。
    pub fn build(n: usize) -> Self {
        let (items, recipes) = mw_sandbox::builtin().unwrap();
        let stack = |key: &str| {
            let id = items.id(key).unwrap();
            Some(ItemStack::new(id, items.max_stack(id)))
        };
        let slots = [stack("iron_ore"), None, stack("coal"), None];
        Self {
            all: vec![(slots, Burn::default()); n],
            items,
            recipes,
        }
    }

    /// 推进一刻，每座都必须在烧。
    pub fn step(&mut self) {
        for (slots, burn) in &mut self.all {
            let changed = step_furnace(slots, burn, &self.items, &self.recipes, TICK_MS);
            assert!(changed, "熔炉停工，场景跑空");
        }
    }

    /// 进度、余火与各槽数量混成的摘要。
    pub fn digest(&self) -> u64 {
        self.all.iter().fold(0, |hash, (slots, burn)| {
            let count = slots.iter().flatten().fold(0, |a, s| a * 100 + s.count);
            hash.rotate_left(5).wrapping_mul(31)
                ^ burn.progress_ms
                ^ (burn.fuel_left_ms << 16)
                ^ (u64::from(count) << 32)
        })
    }
}
