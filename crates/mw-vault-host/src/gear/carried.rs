//! 在背包和库网之间搬的物品内容。

use mw_items::{ItemData, ItemRegistry, ItemStack};

/// 在背包和库网之间搬的一件物品：登记键加附加数据。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Carried {
    /// 物品登记键。
    pub item: String,
    /// 附加数据，按键升序。
    pub data: Vec<(String, Vec<u8>)>,
}

impl Carried {
    /// 没有附加数据的物品。
    pub fn plain(item: &str) -> Self {
        Self {
            item: item.into(),
            data: Vec::new(),
        }
    }

    /// 从运行期物品堆取出内容。
    pub fn of(items: &ItemRegistry, stack: ItemStack) -> Self {
        let data = stack.data.and_then(|d| items.try_item_data(d));
        Self {
            item: items.get(stack.item).key.clone(),
            data: data.map_or_else(Vec::new, |m| {
                m.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
            }),
        }
    }

    /// 还原为一件物品；物品不存在时为 `None`。
    pub fn stack(&self, items: &ItemRegistry) -> Option<ItemStack> {
        let data: ItemData = self.data.iter().cloned().collect();
        let mut out = ItemStack::new(items.id(&self.item)?, 1);
        out.data = items.intern_data(data);
        Some(out)
    }
}
