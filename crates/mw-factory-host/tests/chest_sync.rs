//! 服务端箱子与物品管的同步：刷新、只写回变化的格子、占位格子不可改、放不下的货物返回、被拆的箱子清空。

use mw_factory_host::{ChestSource, ChestSync, SourceSlot};
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_mod_logistics::site::{ChestAccess, Containers};
use mw_world::{BlockPos, Chunk, ChunkPos, Registry, World, AIR};
use std::collections::BTreeMap;

const AT: BlockPos = BlockPos::new(3, 2, 1);

#[derive(Default)]
struct Fake {
    chests: BTreeMap<[i32; 3], Vec<Option<SourceSlot>>>,
    /// 物品 9 每格最多 16 件，其余 64。
    writes: usize,
}

impl ChestSource for Fake {
    fn slots(&self, pos: [i32; 3]) -> Option<Vec<Option<SourceSlot>>> {
        self.chests.get(&pos).cloned()
    }

    fn write(
        &mut self,
        pos: [i32; 3],
        len: usize,
        changes: &[(usize, Option<(u32, u32)>)],
    ) -> Vec<(u32, u32)> {
        self.writes += 1;
        let slots = self.chests.entry(pos).or_insert_with(|| vec![None; len]);
        let mut overflow = Vec::new();
        for &(i, new) in changes {
            match new {
                None => slots[i] = None,
                Some((item, count)) => {
                    let cap = if item == 9 { 16 } else { 64 };
                    let kept = count.min(cap);
                    slots[i] = Some(SourceSlot::Plain(item, kept));
                    if count > kept {
                        overflow.push((item, count - kept));
                    }
                }
            }
        }
        overflow
    }
}

fn site() -> (World, Containers) {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.set_block(
        AT,
        mw_world::BlockRegistry::lookup(&reg, "base:chest").unwrap(),
    );
    let containers = Containers::new(&reg, 64);
    (world, containers)
}

fn handle(world: &World, cache: &mut Containers) -> mw_logistics::client::Shared<dyn ItemStore> {
    cache.chest_endpoint(world, AT).unwrap().1
}

fn source() -> Fake {
    let mut f = Fake::default();
    let mut slots = vec![None; 27];
    slots[0] = Some(SourceSlot::Plain(5, 10));
    slots[1] = Some(SourceSlot::Foreign);
    f.chests.insert([AT.x, AT.y, AT.z], slots);
    f
}

fn held(h: &mw_logistics::client::Shared<dyn ItemStore>, item: u32) -> u32 {
    h.read().unwrap().held(item).unwrap()
}

#[test]
fn refresh_brings_the_server_content_in_and_an_untouched_chest_writes_nothing() {
    let (world, mut cache) = site();
    let h = handle(&world, &mut cache);
    let mut src = source();
    let mut sync = ChestSync::default();
    sync.refresh(&cache, &src);
    assert_eq!(held(&h, 5), 10);
    let out = sync.write_back(&cache, &mut src);
    assert!(!out.touched && out.overflow.is_empty());
    assert_eq!(src.writes, 0);
}

#[test]
fn only_changed_slots_are_written_back_and_foreign_slots_survive() {
    let (world, mut cache) = site();
    let h = handle(&world, &mut cache);
    let mut src = source();
    let mut sync = ChestSync::default();
    sync.refresh(&cache, &src);
    // 工厂放进 7 件物品 6，取走 4 件物品 5。
    assert_eq!(h.write().unwrap().give(Stack { item: 6, count: 7 }), 7);
    let took = h.write().unwrap().take(4, &|i| i == 5).unwrap();
    assert_eq!((took.item, took.count), (5, 4));
    let out = sync.write_back(&cache, &mut src);
    assert!(out.touched && out.overflow.is_empty());
    let slots = &src.chests[&[AT.x, AT.y, AT.z]];
    assert_eq!(slots[0], Some(SourceSlot::Plain(5, 6)));
    assert_eq!(slots[1], Some(SourceSlot::Foreign), "占位格子原样保留");
    let added: u32 = slots
        .iter()
        .flatten()
        .filter_map(|s| match s {
            SourceSlot::Plain(6, n) => Some(*n),
            _ => None,
        })
        .sum();
    assert_eq!(added, 7);
    // 再来一次什么都没变，不再写。
    let writes = src.writes;
    assert!(!sync.write_back(&cache, &mut src).touched);
    assert_eq!(src.writes, writes);
}

#[test]
fn what_the_server_cannot_hold_comes_back_as_overflow() {
    let (world, mut cache) = site();
    let h = handle(&world, &mut cache);
    let mut src = source();
    let mut sync = ChestSync::default();
    sync.refresh(&cache, &src);
    assert_eq!(h.write().unwrap().give(Stack { item: 9, count: 40 }), 40);
    let out = sync.write_back(&cache, &mut src);
    // 物品 9 每格最多 16 件：一格 40 件写回后留 16、返回 24。
    assert_eq!(out.overflow.len(), 1);
    assert_eq!(out.overflow[0], (AT, 9, 24));
}

#[test]
fn a_chest_the_server_no_longer_has_is_emptied() {
    let (world, mut cache) = site();
    let h = handle(&world, &mut cache);
    let mut src = source();
    let mut sync = ChestSync::default();
    sync.refresh(&cache, &src);
    assert_eq!(held(&h, 5), 10);
    src.chests.clear();
    sync.clear_removed(&cache, &src);
    assert_eq!(held(&h, 5), 0, "服务端拆箱时已掉过，这边不再重复");
}

#[test]
fn a_new_chest_the_server_has_not_created_yet_is_created_on_write() {
    let (world, mut cache) = site();
    let h = handle(&world, &mut cache);
    let mut src = Fake::default();
    let mut sync = ChestSync::default();
    sync.refresh(&cache, &src);
    assert_eq!(h.write().unwrap().give(Stack { item: 5, count: 3 }), 3);
    let out = sync.write_back(&cache, &mut src);
    assert!(out.touched);
    assert_eq!(src.chests[&[AT.x, AT.y, AT.z]].len(), 27);
}

/// 抽屉柜：服务端容器带每格容量，刷新沿用它，管线放进的 1500 件整格写回，不被物品堆叠上限截断。
struct DrawerFake(Fake);

impl ChestSource for DrawerFake {
    fn slots(&self, pos: [i32; 3]) -> Option<Vec<Option<SourceSlot>>> {
        self.0.slots(pos)
    }
    fn slot_cap(&self, _pos: [i32; 3]) -> Option<u32> {
        Some(2048)
    }
    fn write(
        &mut self,
        pos: [i32; 3],
        len: usize,
        changes: &[(usize, Option<(u32, u32)>)],
    ) -> Vec<(u32, u32)> {
        let slots = self.0.chests.entry(pos).or_insert_with(|| vec![None; len]);
        for &(i, new) in changes {
            slots[i] = new.map(|(item, count)| SourceSlot::Plain(item, count.min(2048)));
        }
        Vec::new()
    }
}

#[test]
fn a_drawer_keeps_its_own_capacity_through_refresh_and_write_back() {
    let (mut world, mut cache) = site();
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    world.set_block(
        AT,
        mw_world::BlockRegistry::lookup(&reg, "base:drawer_1").unwrap(),
    );
    let h = handle(&world, &mut cache);
    let mut src = DrawerFake(Fake::default());
    src.0.chests.insert([AT.x, AT.y, AT.z], vec![None]);
    let mut sync = ChestSync::default();
    sync.refresh(&cache, &src);
    assert_eq!(
        h.write().unwrap().give(Stack {
            item: 5,
            count: 1500
        }),
        1500
    );
    let out = sync.write_back(&cache, &mut src);
    assert!(out.touched && out.overflow.is_empty());
    assert_eq!(
        src.0.chests[&[AT.x, AT.y, AT.z]][0],
        Some(SourceSlot::Plain(5, 1500))
    );
    // 下一轮刷新后容量仍是 2048：再放 1000 只收 548。
    sync.refresh(&cache, &src);
    assert_eq!(
        h.write().unwrap().give(Stack {
            item: 5,
            count: 1000
        }),
        548
    );
}
