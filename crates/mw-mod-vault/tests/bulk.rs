//! 巨库：层数决定容量，指定物品后只收它，拆层和拆控制器都不丢东西。
use mw_mod_vault::{disk_for, Network};
use mw_vault::bulk::{self, CELL_CAPACITY};
use mw_vault::media::Medium;
use mw_vault::register_vault_blocks;
use mw_world::{BlockPos, BlockRegistry, Registry, World, WorldEvent, AIR};

const CORE: BlockPos = BlockPos::new(3, 0, 0);
const LINE: BlockPos = BlockPos::new(2, 0, 0);
const TERM: BlockPos = BlockPos::new(1, 0, 0);

struct Rig {
    blocks: Registry,
    map: World,
    net: Network,
}

impl Rig {
    fn set(&mut self, pos: BlockPos, key: &str) {
        let new = if key.is_empty() {
            AIR
        } else {
            self.blocks.lookup(key).unwrap()
        };
        let event = WorldEvent::BlockChanged { pos, old: AIR, new };
        self.net.apply(&self.map, &[event]);
    }

    fn layer(&mut self, y: i32) {
        for x in -2..=2 {
            for z in -2..=2 {
                self.set(CORE.offset([x, y, z]), "base:vault_bulk_cell");
            }
        }
    }

    fn capacity(&self) -> u64 {
        self.net.stored().disk(CORE, 0).unwrap().limits.total
    }
}

fn rig() -> Rig {
    let mut blocks = Registry::new();
    register_vault_blocks(&mut blocks).unwrap();
    let net = Network::new(&blocks);
    let mut r = Rig {
        blocks,
        map: World::new(),
        net,
    };
    r.set(TERM, "base:vault_term");
    r.set(LINE, "base:vault_line_light");
    r.set(CORE, "base:vault_bulk_core");
    r
}

fn lock(r: &mut Rig, key: u32) -> bool {
    let mut store = r.net.racks().eject(CORE, 0).unwrap();
    let done = bulk::lock(&mut store, Some(key));
    r.net.racks().insert(CORE, 0, store).unwrap();
    done
}

#[test]
fn full_layers_set_the_capacity_up_to_five_hundred_billion() {
    let mut r = rig();
    assert_eq!(r.capacity(), 0);
    r.layer(2);
    assert_eq!(r.capacity(), 0, "第一层没满，上面的层不算");
    r.layer(1);
    assert_eq!(r.capacity(), 2 * 25 * CELL_CAPACITY);
    for y in 3..=21 {
        r.layer(y);
    }
    assert_eq!(r.capacity(), 500_000_000_000);
}

#[test]
fn takes_only_the_chosen_item_and_keeps_it_when_damaged() {
    let mut r = rig();
    r.layer(1);
    // 收不进时网络报拒绝，数量算零。
    let put = |r: &mut Rig, key, n| r.net.put(TERM, Medium::Item, key, n).unwrap().unwrap_or(0);
    assert_eq!(put(&mut r, 7, 10), 0, "没指定物品前什么都不收");
    assert!(lock(&mut r, 7));
    assert_eq!(put(&mut r, 7, 20_000_000_000), 20_000_000_000);
    assert_eq!(put(&mut r, 8, 10), 0);
    assert!(!lock(&mut r, 8), "有东西时换不了");

    r.set(CORE.offset([0, 1, 0]), "");
    assert_eq!(r.capacity(), 0);
    assert_eq!(put(&mut r, 7, 1), 0);
    let got = r.net.take(TERM, Medium::Item, 7, 5, 5).unwrap().unwrap();
    assert_eq!(got, 5);

    r.set(CORE, "");
    assert!(
        r.net.racks().take_all(CORE).is_empty(),
        "内容不会变成盘掉出来"
    );
    r.set(CORE, "base:vault_bulk_core");
    r.layer(1);
    let store = r.net.stored().disk(CORE, 0).unwrap();
    assert_eq!(store.count(7), 20_000_000_000 - 5);
}

#[test]
fn chosen_item_fills_the_bulk_store_before_ordinary_disks() {
    let mut r = rig();
    r.layer(1);
    let rack = BlockPos::new(2, 0, 1);
    r.set(rack, "base:vault_rack");
    let disk = disk_for("vault_disk_1").unwrap();
    r.net.racks().insert(rack, 0, disk).unwrap();
    assert!(lock(&mut r, 7));
    r.net.put(TERM, Medium::Item, 7, 100).unwrap().unwrap();
    assert_eq!(r.net.stored().disk(rack, 0).unwrap().used(), 0);
    assert_eq!(r.net.stored().disk(CORE, 0).unwrap().used(), 100);
}

#[test]
fn an_empty_bulk_store_leaves_with_its_controller() {
    let mut r = rig();
    r.set(CORE, "");
    assert!(r.net.stored().disk(CORE, 0).is_none());
}

fn toggle_void(r: &mut Rig, on: bool) -> bool {
    let mut store = r.net.racks().eject(CORE, 0).unwrap();
    let done = bulk::set_void(&mut store, on);
    r.net.racks().insert(CORE, 0, store).unwrap();
    done
}

#[test]
fn overflow_is_destroyed_only_after_the_player_turns_it_on() {
    let mut r = rig();
    r.layer(1);
    let rack = BlockPos::new(2, 0, 1);
    r.set(rack, "base:vault_rack");
    let disk = disk_for("vault_disk_1").unwrap();
    r.net.racks().insert(rack, 0, disk).unwrap();
    let full = 25 * CELL_CAPACITY;
    let put = |r: &mut Rig, n| r.net.put(TERM, Medium::Item, 7, n).unwrap().unwrap_or(0);
    let on_disk = |r: &Rig| r.net.stored().disk(rack, 0).unwrap().used();

    assert!(!toggle_void(&mut r, true), "没指定物品时开不了");
    assert!(lock(&mut r, 7));
    assert_eq!(put(&mut r, full), full);
    assert_eq!(put(&mut r, 10), 10);
    assert_eq!(on_disk(&r), 10, "默认关：多出的去存储盘");

    assert!(toggle_void(&mut r, true));
    assert_eq!(put(&mut r, 100), 100, "算收下了");
    assert_eq!(on_disk(&r), 10, "不再占存储盘");
    assert_eq!(r.net.stored().disk(CORE, 0).unwrap().used(), full);

    // 取走一些后先补满，再销毁多出的。
    let got = r.net.take(TERM, Medium::Item, 7, 30, 30).unwrap().unwrap();
    assert_eq!(got, 30);
    assert_eq!(put(&mut r, 50), 50);

    // 储量层拆光时没有容量，什么都不销毁。
    r.set(CORE.offset([0, 1, 0]), "");
    assert_eq!(r.capacity(), 0);
    let before = on_disk(&r);
    assert_eq!(put(&mut r, 5), 5);
    assert_eq!(on_disk(&r), before + 5);
}

#[test]
fn choosing_another_item_turns_destroying_off() {
    let mut r = rig();
    r.layer(1);
    assert!(lock(&mut r, 7));
    assert!(toggle_void(&mut r, true));
    assert!(lock(&mut r, 7), "再点一次同一种，开关不变");
    assert!(r.net.stored().disk(CORE, 0).unwrap().void_overflow);
    assert!(lock(&mut r, 8));
    assert!(!r.net.stored().disk(CORE, 0).unwrap().void_overflow);
}
