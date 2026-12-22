//! 工程单位在工程仓和料箱里存取：挖出的放进去，施工用的取出来，结果写成一份暂存差量。

use crate::hopper::{room, Port};
use crate::{Containers, ContainersStage, Write};
use mw_items::ItemStack;
use std::collections::BTreeMap;

/// 往 `pos` 处的普通容器放进 `add`（物品键与件数），再取走 `take` 一件的差量。
///
/// 只碰没有附加数据的物品。没有容器、放不下或没有可取的时返回 `None`，不会只做一半。
pub fn supply_stage(
    state: &Containers,
    pos: [i32; 3],
    add: &[(String, u32)],
    take: Option<&str>,
) -> Option<ContainersStage> {
    let chest = state.get(pos)?;
    let items = state.items();
    let mut slots = chest.slots().to_vec();
    for (key, count) in add {
        let stack = ItemStack::new(items.id(key)?, 1);
        for _ in 0..*count {
            let j = room(&slots, Port::Store, false, &stack, items)?;
            slots[j] = Some(stack.with_count(slots[j].map_or(0, |s| s.count) + 1));
        }
    }
    if let Some(key) = take {
        let id = items.id(key)?;
        let plain = |s: &Option<ItemStack>| s.is_some_and(|s| s.item == id && s.data.is_none());
        let j = slots.iter().rposition(plain)?;
        let stack = slots[j]?;
        slots[j] = (stack.count > 1).then(|| stack.with_count(stack.count - 1));
    }
    let image = slots
        .iter()
        .map(|s| s.map(|s| (chest.key_of(&s), s.count)))
        .collect();
    let mut stage = ContainersStage::default();
    stage.put(pos, Write::Image(image));
    Some(stage)
}

/// 按 `boxes` 的顺序放进 `count` 件 `key` 的差量。合起来放不下或物品不认识时返回 `None`。
pub fn supply_put(
    state: &Containers,
    boxes: &[[i32; 3]],
    key: &str,
    count: u32,
) -> Option<ContainersStage> {
    let items = state.items();
    let one = ItemStack::new(items.id(key)?, 1);
    let mut left = count;
    let mut stage = ContainersStage::default();
    for &at in boxes {
        let Some(chest) = state.get(at) else {
            continue;
        };
        let mut slots = chest.slots().to_vec();
        let before = left;
        while left > 0 {
            let Some(j) = room(&slots, Port::Store, false, &one, items) else {
                break;
            };
            slots[j] = Some(one.with_count(slots[j].map_or(0, |s| s.count) + 1));
            left -= 1;
        }
        if left != before {
            let image = slots
                .iter()
                .map(|s| s.map(|s| (chest.key_of(&s), s.count)))
                .collect();
            stage.put(at, Write::Image(image));
        }
    }
    (left == 0).then_some(stage)
}

/// `boxes` 各容器里没有附加数据的物品合计，按物品键。没有容器的坐标跳过。
pub fn supply_stock(state: &Containers, boxes: &[[i32; 3]]) -> BTreeMap<String, u32> {
    let mut out = BTreeMap::new();
    for chest in boxes.iter().filter_map(|&at| state.get(at)) {
        for s in chest.slots().iter().flatten().filter(|s| s.data.is_none()) {
            *out.entry(chest.key_of(s).item).or_insert(0) += s.count;
        }
    }
    out
}

/// 按 `boxes` 的顺序取走 `want`（物品键与件数）的差量，只取没有附加数据的物品。
/// 合计不够时返回 `None`，不会只取一部分。
pub fn supply_take(
    state: &Containers,
    boxes: &[[i32; 3]],
    want: &BTreeMap<String, u32>,
) -> Option<ContainersStage> {
    let mut left = want.clone();
    left.retain(|_, n| *n > 0);
    let mut stage = ContainersStage::default();
    for &at in boxes {
        if left.is_empty() {
            break;
        }
        let Some(chest) = state.get(at) else {
            continue;
        };
        let mut touched = false;
        let mut slots = chest.slots().to_vec();
        for slot in slots.iter_mut().rev() {
            let Some(s) = slot.filter(|s| s.data.is_none()) else {
                continue;
            };
            let Some(need) = left.get_mut(&chest.key_of(&s).item) else {
                continue;
            };
            let n = s.count.min(*need);
            *need -= n;
            touched |= n > 0;
            *slot = (s.count > n).then(|| s.with_count(s.count - n));
        }
        if touched {
            let image = slots
                .iter()
                .map(|s| s.map(|s| (chest.key_of(&s), s.count)))
                .collect();
            stage.put(at, Write::Image(image));
        }
        left.retain(|_, n| *n > 0);
    }
    left.is_empty().then_some(stage)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{commit, Chest};
    use std::sync::Arc;

    const AT: [i32; 3] = [1, 2, 3];

    fn depot(slots: usize) -> Containers {
        let items = Arc::new(
            mw_items::ItemRegistry::from_json(
                r#"{"items":[{"key":"cobble","name":"圆石","category":"block"}]}"#,
            )
            .unwrap(),
        );
        let mut all = Containers::new(items.clone());
        all.insert(AT, Chest::from_slots(vec![None; slots], items));
        all
    }

    fn total(all: &Containers) -> u32 {
        let slots = all.get(AT).unwrap().slots();
        slots.iter().flatten().map(|s| s.count).sum()
    }

    #[test]
    fn spoil_goes_in_and_material_comes_out() {
        let mut all = depot(1);
        let key = "cobble".to_owned();
        let one = [(key.clone(), 1)];
        assert!(supply_stage(&all, AT, &[], Some(&key)).is_none(), "空仓");
        for _ in 0..64 {
            let stage = supply_stage(&all, AT, &one, None).unwrap();
            commit(&mut all, stage, 0);
        }
        assert_eq!(total(&all), 64);
        assert!(supply_stage(&all, AT, &one, None).is_none(), "满仓");
        let stage = supply_stage(&all, AT, &[], Some(&key)).unwrap();
        commit(&mut all, stage, 0);
        assert_eq!(total(&all), 63);
        assert!(supply_stage(&all, [0; 3], &one, None).is_none(), "没有仓");
    }

    #[test]
    fn a_batch_is_drawn_across_boxes_or_not_at_all() {
        let mut all = depot(1);
        let far = [9, 2, 3];
        let items = all.items().clone();
        all.insert(far, Chest::from_slots(vec![None; 1], items));
        let key = "cobble".to_owned();
        for (at, n) in [(AT, 5), (far, 7)] {
            let stage = supply_stage(&all, at, &[(key.clone(), n)], None).unwrap();
            commit(&mut all, stage, 0);
        }
        let boxes = [AT, [0; 3], far];
        assert_eq!(supply_stock(&all, &boxes)[&key], 12);
        let want = |n| BTreeMap::from([(key.clone(), n)]);
        assert!(supply_take(&all, &boxes, &want(13)).is_none());
        // 放不下整批就不放；放得下时先填排在前面的。
        assert!(supply_put(&all, &boxes, &key, 200).is_none());
        let put = supply_put(&all, &boxes, &key, 60).unwrap();
        assert_eq!(put.writes.len(), 2);
        let stage = supply_take(&all, &boxes, &want(9)).unwrap();
        commit(&mut all, stage, 0);
        assert_eq!(total(&all), 0, "先取排在前面的");
        assert_eq!(supply_stock(&all, &boxes)[&key], 3);
        assert!(supply_take(&all, &boxes, &want(0))
            .unwrap()
            .writes
            .is_empty());
    }
}
