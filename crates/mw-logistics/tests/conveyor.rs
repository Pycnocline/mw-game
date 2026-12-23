//! 传送带与机械臂的纯规则：走带、堵住、迎面、拐弯和传动范围。

use mw_coord::coord;
use mw_logistics::conveyor::{step, turned, Cell, Cells, Ports, BELT_REACH};
use mw_world::BlockPos;
use std::collections::BTreeSet;

const EAST: [i32; 3] = [1, 0, 0];
const WEST: [i32; 3] = [-1, 0, 0];
const SOUTH: [i32; 3] = [0, 0, 1];

fn at(x: i32) -> BlockPos {
    BlockPos::new(coord(x), 0, 0)
}

/// 只收 `room` 件、有 `stock` 件可取的存储。
#[derive(Default)]
struct Store {
    room: u32,
    got: u32,
    stock: u32,
}

impl Ports for Store {
    fn give(&mut self, _to: BlockPos, _from: BlockPos, _item: u32) -> bool {
        let free = self.got < self.room;
        self.got += u32::from(free);
        free
    }

    fn take(&mut self, _from: BlockPos, _to: BlockPos) -> Option<u32> {
        self.stock = self.stock.checked_sub(1)?;
        Some(7)
    }
}

fn belts(n: i32, dir: [i32; 3]) -> Cells {
    (0..n).map(|x| (at(x), Cell::new(false, dir))).collect()
}

fn run(cells: &mut Cells, store: &mut Store, steps: u32) {
    let moving: BTreeSet<BlockPos> = cells.keys().copied().collect();
    for _ in 0..steps {
        step(cells, &moving, store);
    }
}

fn riding(cells: &Cells) -> usize {
    cells.values().flat_map(|c| c.slots).flatten().count()
}

#[test]
fn a_full_line_advances_one_slot_each_period() {
    let mut cells = belts(3, EAST);
    for c in cells.values_mut() {
        c.slots = [Some(1), Some(1)];
    }
    let mut store = Store {
        room: 100,
        ..Store::default()
    };
    run(&mut cells, &mut store, 1);
    assert_eq!((store.got, riding(&cells)), (1, 5));
    run(&mut cells, &mut store, 5);
    assert_eq!((store.got, riding(&cells)), (6, 0));
}

#[test]
fn a_blocked_line_keeps_everything() {
    let mut cells = belts(3, EAST);
    cells.get_mut(&at(0)).unwrap().slots = [Some(1), Some(1)];
    let mut store = Store::default();
    run(&mut cells, &mut store, 20);
    assert_eq!(cells[&at(2)].slots, [Some(1), Some(1)]);
    assert_eq!(riding(&cells), 2);
}

#[test]
fn one_item_crosses_one_slot_per_period() {
    let mut cells = belts(4, EAST);
    cells.get_mut(&at(0)).unwrap().slots[0] = Some(1);
    let mut store = Store::default();
    run(&mut cells, &mut store, 3);
    assert_eq!(cells[&at(1)].slots, [None, Some(1)]);
}

#[test]
fn head_on_belts_never_swap_cargo() {
    let mut cells = belts(1, EAST);
    cells.insert(at(1), Cell::new(false, WEST));
    cells.get_mut(&at(0)).unwrap().slots[1] = Some(1);
    let mut store = Store::default();
    run(&mut cells, &mut store, 4);
    assert_eq!(cells[&at(0)].slots[1], Some(1));
    assert_eq!(cells[&at(1)].slots, [None, None]);
}

#[test]
fn an_arm_takes_one_period_and_delivers_the_next() {
    let mut cells: Cells = [(at(0), Cell::new(true, EAST))].into();
    let mut store = Store {
        room: 10,
        stock: 2,
        got: 0,
    };
    run(&mut cells, &mut store, 1);
    assert_eq!((cells[&at(0)].slots[0], store.got), (Some(7), 0));
    run(&mut cells, &mut store, 2);
    assert_eq!((cells[&at(0)].slots[0], store.got), (None, 2));
}

#[test]
fn rotation_follows_the_belts_and_stops_at_its_reach() {
    let n = BELT_REACH as i32 + 5;
    let mut cells = belts(n, EAST);
    cells.insert(BlockPos::new(0, 0, -1), Cell::new(true, SOUTH));
    let direct = BTreeSet::from([at(2)]);
    let moving = turned(&cells, &direct);
    assert!(moving.contains(&at(0)), "往上游也传");
    assert!(moving.contains(&at(BELT_REACH as i32 + 2)));
    assert!(!moving.contains(&at(BELT_REACH as i32 + 3)));
    assert!(
        moving.contains(&BlockPos::new(0, 0, -1)),
        "挨着的机械臂跟着动"
    );
    assert!(turned(&cells, &BTreeSet::new()).is_empty());
}
