//! 背囊规则：布袋、皮背包、加固背包的格数，以及背包捡拾过滤。
//! 格数通过 [`Expand::Pack`] 交给玩家状态的背部槽，过滤表只决定“哪些地面物品可以自动入包”。
//! 纯逻辑、整数运算。

use crate::expand::Expand;
use crate::inventory::Inventory;
use crate::item::{ItemId, ItemRegistry, ItemStack};

/// 捡拾过滤表最多容纳的物品种类数。
pub const FILTER_MAX: usize = 9;

/// 三档背囊。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pack {
    /// 布袋，t0，9 格。
    Cloth,
    /// 皮背包，t1，18 格。
    Leather,
    /// 加固背包，t2，36 格。
    Reinforced,
}

impl Pack {
    /// 全部背囊，按档位升序。
    pub const ALL: [Pack; 3] = [Pack::Cloth, Pack::Leather, Pack::Reinforced];

    /// 登记册里的物品标识。
    pub fn key(self) -> &'static str {
        match self {
            Pack::Cloth => "base:pack_cloth",
            Pack::Leather => "base:pack_leather",
            Pack::Reinforced => "base:pack_reinforced",
        }
    }

    /// 由物品标识反查背囊。
    pub fn from_key(key: &str) -> Option<Pack> {
        Self::ALL.into_iter().find(|p| p.key() == key)
    }

    /// 额外格数：9、18、36。
    pub fn slots(self) -> usize {
        match self {
            Pack::Cloth => 9,
            Pack::Leather => 18,
            Pack::Reinforced => 36,
        }
    }

    /// 对应的扩容部件，供物品数据声明背部槽收纳包。
    pub fn expand(self) -> Expand {
        Expand::Pack {
            slots: self.slots(),
        }
    }
}

/// 过滤表的含义。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterMode {
    /// 只自动捡拾表内物品。
    Only,
    /// 表内物品不自动捡拾。
    Except,
}

/// 背包捡拾过滤表：至多 [`FILTER_MAX`] 种物品，空表放行一切。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PickupFilter {
    /// 过滤含义。
    pub mode: FilterMode,
    items: Vec<ItemId>,
}

impl PickupFilter {
    /// 空过滤表。
    pub fn new(mode: FilterMode) -> Self {
        Self {
            mode,
            items: Vec::new(),
        }
    }

    /// 表内物品，按加入顺序。
    pub fn items(&self) -> &[ItemId] {
        &self.items
    }

    /// 加入一种物品；已在表内或表已满返回假。
    pub fn add(&mut self, item: ItemId) -> bool {
        if self.items.len() >= FILTER_MAX || self.items.contains(&item) {
            return false;
        }
        self.items.push(item);
        true
    }

    /// 移除一种物品；不在表内返回假。
    pub fn remove(&mut self, item: ItemId) -> bool {
        let before = self.items.len();
        self.items.retain(|&i| i != item);
        self.items.len() != before
    }

    /// 地面物品能否自动入包。
    pub fn allows(&self, item: ItemId) -> bool {
        if self.items.is_empty() {
            return true;
        }
        self.items.contains(&item) == (self.mode == FilterMode::Only)
    }

    /// 捡拾：被过滤的留在地上（原样返回），其余尽量放入 `inv`，返回没放下的部分。
    pub fn pickup(
        &self,
        reg: &ItemRegistry,
        inv: &mut Inventory,
        stack: ItemStack,
    ) -> Option<ItemStack> {
        if self.allows(stack.item) {
            inv.insert(reg, stack)
        } else {
            Some(stack)
        }
    }

    /// 存档文本：模式加物品标识列表。
    pub fn to_json(&self, reg: &ItemRegistry) -> String {
        let keys: Vec<&str> = self
            .items
            .iter()
            .map(|&i| reg.get(i).key.as_str())
            .collect();
        let mode = if self.mode == FilterMode::Only {
            "only"
        } else {
            "except"
        };
        serde_json::json!({ "mode": mode, "items": keys }).to_string()
    }

    /// 读回存档；未知物品与超出上限的项丢弃，文本损坏返回 `None`。
    pub fn from_json(reg: &ItemRegistry, text: &str) -> Option<Self> {
        let v: serde_json::Value = serde_json::from_str(text).ok()?;
        let mode = match v.get("mode")?.as_str()? {
            "only" => FilterMode::Only,
            "except" => FilterMode::Except,
            _ => return None,
        };
        let mut f = Self::new(mode);
        for k in v.get("items")?.as_array()? {
            if let Some(id) = k.as_str().and_then(|k| reg.id(k)) {
                f.add(id);
            }
        }
        Some(f)
    }
}
