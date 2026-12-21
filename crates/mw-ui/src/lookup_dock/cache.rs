//! 查询栏常驻时每帧都要画：物品顺序、当前配方和过滤后的配方表只在输入变了才重算。

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use mw_items::lookup::{how_to_make, search, used_for, Availability};
use mw_items::{Inventory, ItemId, ItemRegistry, ItemStack, RecipeRegistry};

use super::DockMode;

/// 配方表的身份：地址加条数。
type Table = (usize, usize);

fn table(recipes: &RecipeRegistry) -> Table {
    (std::ptr::from_ref(recipes) as usize, recipes.all().len())
}

#[derive(Debug, PartialEq)]
struct CardKey {
    item: ItemId,
    mode: DockMode,
    page: usize,
    inv: Vec<Option<ItemStack>>,
    table: Table,
}

/// 卡片上的配方标识、缺料情况、页号与总页数。
pub(crate) type Card = (String, Availability, usize, usize);

type Order = (String, Vec<String>, usize);
type Scoped = (Table, BTreeSet<String>);

#[derive(Debug, Default)]
pub(crate) struct Cache {
    order: RefCell<Option<(Order, Rc<[ItemId]>)>>,
    card: RefCell<Option<(CardKey, Option<Card>)>>,
    scoped: RefCell<Option<(Scoped, Rc<RecipeRegistry>)>>,
}

impl Cache {
    /// 搜索结果；没在搜索时收藏的物品按收藏顺序排在最前。
    pub(crate) fn order(&self, reg: &ItemRegistry, query: &str, marks: &[String]) -> Rc<[ItemId]> {
        let mut slot = self.order.borrow_mut();
        if let Some((key, list)) = slot.as_ref() {
            if key.0 == query && key.1 == marks && key.2 == reg.len() {
                return list.clone();
            }
        }
        let mut list = search(reg, query);
        if query.is_empty() {
            let front: Vec<ItemId> = marks.iter().filter_map(|k| reg.id(k)).collect();
            list.retain(|id| !front.contains(id));
            list.splice(0..0, front);
        }
        let list: Rc<[ItemId]> = list.into();
        let key = (query.to_owned(), marks.to_vec(), reg.len());
        *slot = Some((key, list.clone()));
        list
    }

    pub(super) fn card(
        &self,
        recipes: &RecipeRegistry,
        inv: &Inventory,
        item: ItemId,
        mode: DockMode,
        page: usize,
    ) -> Option<Card> {
        let key = CardKey {
            item,
            mode,
            page,
            inv: inv.slots().to_vec(),
            table: table(recipes),
        };
        let mut slot = self.card.borrow_mut();
        if let Some((_, card)) = slot.as_ref().filter(|(k, _)| *k == key) {
            return card.clone();
        }
        let list = match mode {
            DockMode::HowToMake => how_to_make(recipes, item, inv),
            DockMode::UsedFor => used_for(recipes, item, inv),
            DockMode::Fluids => Vec::new(),
        };
        let total = list.len();
        let card = total.checked_sub(1).map(|last| {
            let page = page.min(last);
            let (recipe, avail) = &list[page];
            (recipe.id.clone(), avail.clone(), page, total)
        });
        *slot = Some((key, card.clone()));
        card
    }

    /// 只留 `stations` 里配方站的配方表；`build` 只在表或范围变了时调用。
    pub(crate) fn scoped(
        &self,
        recipes: &RecipeRegistry,
        stations: &BTreeSet<String>,
        build: impl FnOnce() -> RecipeRegistry,
    ) -> Rc<RecipeRegistry> {
        let key = (table(recipes), stations.clone());
        let mut slot = self.scoped.borrow_mut();
        if let Some((_, r)) = slot.as_ref().filter(|(k, _)| *k == key) {
            return r.clone();
        }
        let built = Rc::new(build());
        *slot = Some((key, built.clone()));
        built
    }
}
