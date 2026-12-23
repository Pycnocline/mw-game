use crate::inventory::Inventory;
use crate::item::{ItemId, ItemRegistry, ItemStack};
use crate::recipe::{Recipe, RecipeRegistry};

/// 一条配方对玩家当前背包而言还差什么。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Availability {
    /// 材料是否齐全，齐全即可制作。
    pub craftable: bool,
    /// 仍缺的物品与件数，已够的不列出。
    pub missing: Vec<ItemStack>,
}

/// 对照背包计算配方的缺料；材料齐全时 craftable 为真。
pub fn availability(recipe: &Recipe, inv: &Inventory) -> Availability {
    let missing: Vec<ItemStack> = recipe
        .ingredients()
        .into_iter()
        .filter_map(|need| {
            let have = inv.count(need.item);
            (have < need.count).then(|| ItemStack::new(need.item, need.count - have))
        })
        .collect();
    Availability {
        craftable: missing.is_empty(),
        missing,
    }
}

/// 按名称或标识搜索，忽略大小写。结果按类别、标识排序。空查询返回全部。
pub fn search(reg: &ItemRegistry, query: &str) -> Vec<ItemId> {
    let q = query.trim().to_lowercase();
    let mut found: Vec<ItemId> = reg
        .ids()
        .filter(|&id| {
            let d = reg.get(id);
            q.is_empty() || d.name.to_lowercase().contains(&q) || d.key.to_lowercase().contains(&q)
        })
        .collect();
    // 名字或键与搜索词完全一致的排最前，免得“工作台”被各种带这三个字的设备挤到后面。
    let loose = |d: &crate::ItemDef| q.is_empty() || (d.name.to_lowercase() != q && d.key != q);
    found.sort_by(|&a, &b| {
        let (da, db) = (reg.get(a), reg.get(b));
        (loose(da), da.category, &da.key).cmp(&(loose(db), db.category, &db.key))
    });
    found
}

/// “怎么做”：当前就能做的排前面，其次是缺料种类少的。
pub fn how_to_make<'a>(
    recipes: &'a RecipeRegistry,
    item: ItemId,
    inv: &Inventory,
) -> Vec<(&'a Recipe, Availability)> {
    let mut list: Vec<_> = recipes
        .makers(item)
        .into_iter()
        .map(|r| (r, availability(r, inv)))
        .collect();
    list.sort_by_key(|(_, a)| (!a.craftable, a.missing.len()));
    list
}

/// “能用来做什么”，排序规则相同。
pub fn used_for<'a>(
    recipes: &'a RecipeRegistry,
    item: ItemId,
    inv: &Inventory,
) -> Vec<(&'a Recipe, Availability)> {
    let mut list: Vec<_> = recipes
        .uses(item)
        .into_iter()
        .map(|r| (r, availability(r, inv)))
        .collect();
    list.sort_by_key(|(_, a)| (!a.craftable, a.missing.len()));
    list
}
