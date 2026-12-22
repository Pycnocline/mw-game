use super::*;
use mw_items::ItemId;

struct Fake {
    blocks: BTreeMap<[i32; 3], &'static str>,
    slots: BTreeMap<[i32; 3], Vec<Option<ItemStack>>>,
    locked: Vec<[i32; 3]>,
}

impl HopperWorld for Fake {
    fn block_name(&self, pos: [i32; 3]) -> Option<&str> {
        self.blocks.get(&pos).copied()
    }
    fn slots(&mut self, pos: [i32; 3]) -> Option<Vec<Option<ItemStack>>> {
        self.slots.get(&pos).cloned()
    }
    fn set_slots(&mut self, pos: [i32; 3], slots: Vec<Option<ItemStack>>) {
        self.slots.insert(pos, slots);
    }
    fn allows(&self, _: [i32; 3], target: [i32; 3]) -> bool {
        !self.locked.contains(&target)
    }
}

fn items() -> ItemRegistry {
    ItemRegistry::from_json(
        r#"{"items":[{"key":"stone","name":"石头","category":"block"},
            {"key":"coal","name":"煤","category":"material"}]}"#,
    )
    .unwrap()
}

fn world(cells: &[([i32; 3], &'static str, usize)]) -> Fake {
    Fake {
        blocks: cells.iter().map(|&(p, b, _)| (p, b)).collect(),
        slots: cells.iter().map(|&(p, _, n)| (p, vec![None; n])).collect(),
        locked: Vec::new(),
    }
}

fn count(world: &Fake, pos: [i32; 3], slot: usize) -> u32 {
    world.slots[&pos][slot].map_or(0, |s| s.count)
}

fn put(world: &mut Fake, pos: [i32; 3], slot: usize, item: usize, n: u32) {
    world.slots.get_mut(&pos).unwrap()[slot] = Some(ItemStack::new(ItemId(item as u32), n));
}

#[test]
fn one_item_moves_one_block_per_period() {
    let items = items();
    let mut w = world(&[
        ([0, 2, 0], "base:chest", 27),
        ([0, 1, 0], "base:hopper_floor", 5),
        ([0, 0, 0], "base:hopper_floor", 5),
        ([0, -1, 0], "base:chest", 27),
    ]);
    put(&mut w, [0, 2, 0], 3, 0, 1);
    // 上面的漏斗排在后面处理，下面的排在前面：两种顺序都不能让它一次走两格。
    let order = [[0, 0, 0], [0, 1, 0]];
    for at in [[0, 1, 0], [0, 0, 0], [0, -1, 0]] {
        assert!(step_hoppers(&mut w, &order, &items));
        assert_eq!(count(&w, at, 0), 1, "{at:?}");
    }
    assert!(!step_hoppers(&mut w, &order, &items));
    let mut w = world(&[
        ([0, 1, 0], "base:hopper_floor", 5),
        ([0, 0, 0], "base:hopper_floor", 5),
        ([0, -1, 0], "base:chest", 27),
    ]);
    put(&mut w, [0, 1, 0], 0, 0, 1);
    step_hoppers(&mut w, &[[0, 1, 0], [0, 0, 0]], &items);
    assert_eq!(count(&w, [0, 0, 0], 0), 1);
}

#[test]
fn furnace_sides_follow_the_spout() {
    let items = items();
    let mut w = world(&[
        ([0, 1, 0], "base:hopper_floor", 5),
        ([0, 0, 0], "base:furnace", 4),
        ([-1, 0, 0], "base:hopper_east", 5),
        ([0, -1, 0], "base:hopper_floor", 5),
    ]);
    put(&mut w, [0, 1, 0], 0, 0, 1);
    put(&mut w, [-1, 0, 0], 0, 0, 1);
    put(&mut w, [-1, 0, 0], 1, 1, 1);
    put(&mut w, [0, 0, 0], 3, 0, 1);
    step_hoppers(&mut w, &[[-1, 0, 0], [0, -1, 0], [0, 1, 0]], &items);
    assert_eq!(count(&w, [0, 0, 0], 0), 1, "从上进原料槽");
    assert_eq!(count(&w, [0, 0, 0], 2), 1, "从侧面只收燃料");
    assert_eq!(count(&w, [-1, 0, 0], 0), 1, "石头不是燃料，留在漏斗里");
    assert_eq!(count(&w, [0, -1, 0], 0), 1, "从下只取输出槽");
}

#[test]
fn locked_full_and_unrelated_targets_are_left_alone() {
    let items = items();
    let mut w = world(&[
        ([0, 1, 0], "base:hopper_floor", 5),
        ([0, 0, 0], "base:chest", 1),
    ]);
    put(&mut w, [0, 1, 0], 0, 0, 2);
    w.locked.push([0, 0, 0]);
    assert!(!step_hoppers(&mut w, &[[0, 1, 0]], &items));
    w.locked.clear();
    put(&mut w, [0, 0, 0], 0, 0, 64);
    assert!(!step_hoppers(&mut w, &[[0, 1, 0]], &items));
    w.blocks.insert([0, 0, 0], "base:drawer_1");
    put(&mut w, [0, 0, 0], 0, 0, 1);
    assert!(!step_hoppers(&mut w, &[[0, 1, 0]], &items));
}
