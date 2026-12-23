//! 改过内容的箱子清单，让宿主不必逐个比对全部箱子。
//!
//! 箱子登记到清单后，每次内容真的变了就把自己的位置记上一次，取走清单之前不重复记。
//! 清单只是接线，不属于内容：箱子的副本不带登记，两只箱子相等与否也不看它。

use crate::store::Chest;
use mw_coord::Coord;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};

#[derive(Debug)]
struct Tag {
    at: [Coord; 3],
    listed: AtomicBool,
    list: Weak<List>,
}

type List = Mutex<Vec<Weak<Tag>>>;

fn lock(list: &List) -> MutexGuard<'_, Vec<Weak<Tag>>> {
    list.lock().unwrap_or_else(|e| e.into_inner())
}

/// 一组箱子共用的清单。没人取时，长度不超过在世箱子数的约两倍。
#[derive(Debug, Default)]
pub struct ChangeList(Arc<List>);

impl ChangeList {
    /// 把位于 `at` 的箱子登记进来，并立刻记一次。原来的登记作废。
    pub fn track(&self, chest: &mut Chest, at: [Coord; 3]) {
        chest.mark = Mark(Some(Arc::new(Tag {
            at,
            listed: AtomicBool::new(false),
            list: Arc::downgrade(&self.0),
        })));
        chest.mark.touch();
    }

    /// 取走上次以来改过的箱子位置，次序不定。已经不在了的箱子不列出。
    pub fn drain(&self) -> Vec<[Coord; 3]> {
        let mut list = lock(&self.0);
        list.drain(..)
            .filter_map(|tag| {
                let tag = tag.upgrade()?;
                tag.listed.store(false, Ordering::Release);
                Some(tag.at)
            })
            .collect()
    }
}

/// 箱子身上的登记。
#[derive(Default)]
pub(crate) struct Mark(Option<Arc<Tag>>);

impl Mark {
    /// 内容变了。
    pub(crate) fn touch(&self) {
        let Some(tag) = &self.0 else { return };
        if tag.listed.swap(true, Ordering::AcqRel) {
            return;
        }
        let Some(list) = tag.list.upgrade() else {
            return;
        };
        let mut list = lock(&list);
        // 变长之前先去掉已经不在的箱子，反复拆放箱子也不会一直涨。
        if list.len() == list.capacity() {
            list.retain(|t| t.strong_count() > 0);
            let room = list.len().max(4);
            list.reserve_exact(room);
        }
        list.push(Arc::downgrade(tag));
    }
}

impl Clone for Mark {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl PartialEq for Mark {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Mark {}

impl std::fmt::Debug for Mark {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self.0.as_ref().map(|t| t.at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::ItemStore;
    use crate::Stack;

    const COAL: Stack = Stack { item: 3, count: 5 };

    #[test]
    fn a_chest_is_listed_once_per_drain_and_only_when_its_contents_change() {
        let list = ChangeList::default();
        let mut chest = Chest::new(2, 8);
        list.track(&mut chest, [1, 2, 3]);
        assert_eq!(list.drain(), [[1, 2, 3]], "登记时先记一次");
        assert_eq!(chest.take(1, &|_| true), None);
        chest.clone().give(COAL);
        assert!(list.drain().is_empty(), "没变化、改副本都不算");
        chest.give(COAL);
        chest.give(COAL);
        assert_eq!(list.drain(), [[1, 2, 3]]);
        chest.take(1, &|_| true);
        assert_eq!(list.drain(), [[1, 2, 3]]);
        chest.set_slot(0, None);
        assert_eq!(list.drain(), [[1, 2, 3]]);
        chest.replace(Chest::new(4, 8));
        assert!(list.drain().is_empty(), "整体替换由替换的一方自己记着");
        chest.give(COAL);
        assert_eq!(list.drain(), [[1, 2, 3]], "替换后登记还在");
    }

    #[test]
    fn an_undrained_list_stays_bounded_when_chests_come_and_go() {
        let list = ChangeList::default();
        for x in 0..10_000 {
            list.track(&mut Chest::new(1, 1), [x, 0, 0]);
        }
        assert!(lock(&list.0).len() <= 8);
    }
}
