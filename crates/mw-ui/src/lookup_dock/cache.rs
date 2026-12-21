//! 查询栏常驻时每帧都要画：物品顺序和过滤后的配方表只在输入变了才重算。

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use mw_items::lookup::search;
use mw_items::{ItemId, ItemRegistry, RecipeRegistry};

/// 配方表的身份：地址加条数。
type Table = (usize, usize);

fn table(recipes: &RecipeRegistry) -> Table {
    (std::ptr::from_ref(recipes) as usize, recipes.all().len())
}

type Order = (String, Vec<String>, usize);
type Scoped = (Table, BTreeSet<String>);

#[derive(Debug, Default)]
pub(crate) struct Cache {
    order: RefCell<Option<(Order, Rc<[ItemId]>)>>,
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
