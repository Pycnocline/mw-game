//! 迁移证据：旧存档夹具和迁移前后对照（验收见 #840）。
//!
//! 夹具是逐字节写死的旧格式，不经过当前的编码代码生成，所以编码以后改了，这里会先红。

use mw_logistics::belt::{Line, Segment};
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::Stack;
use mw_machine::register_machine_blocks;
use mw_mod_logistics::site::{Conduits, Containers};
use mw_mod_logistics::{LogisticsModule, LogisticsSnapshot, LOGISTICS_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, StateStore, World as RtWorld, WorldConfig};
use mw_world::{
    put_pos, BlockPos, BlockRegistry, Chunk, ChunkPos, Coord, Registry, World, AIR, WIDE,
};

fn u32s(vals: &[u32]) -> Vec<u8> {
    vals.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// 一格的位置。32 位坐标下就是三个小端整数；换成 64 位后写法随坐标统一格式走。
fn at(x: Coord, y: Coord, z: Coord) -> Vec<u8> {
    let mut b = Vec::new();
    put_pos(&mut b, BlockPos::new(x, y, z));
    if !WIDE {
        assert_eq!(b, [x, y, z].map(|v| v.to_le_bytes()).concat());
    }
    b
}

/// 版本 1：每个箱子固定 27 格，一格写（物品，数量），空格写 0、0。
fn chests_v1() -> Vec<u8> {
    let mut b = vec![1];
    b.extend(u32s(&[1]));
    b.extend(at(1, 2, 3));
    for slot in 0..27u32 {
        match slot {
            0 => b.extend(u32s(&[7, 12])),
            5 => b.extend(u32s(&[8, 64])),
            _ => b.extend(u32s(&[0, 0])),
        }
    }
    b
}

/// 版本 2：每个箱子先写自己的格数。
fn chests_v2() -> Vec<u8> {
    let mut b = vec![2];
    b.extend(u32s(&[2]));
    b.extend(at(1, 2, 3));
    b.extend(u32s(&[27]));
    for slot in 0..27u32 {
        b.extend(if slot == 0 {
            u32s(&[7, 12])
        } else {
            u32s(&[0, 0])
        });
    }
    b.extend(at(10, 0, 0));
    b.extend(u32s(&[36]));
    for slot in 0..36u32 {
        b.extend(if slot == 35 {
            u32s(&[9, 3])
        } else {
            u32s(&[0, 0])
        });
    }
    b
}

/// 储罐：位置、容量、液体编号、毫升；空罐写 0、0。
fn tanks_v1() -> Vec<u8> {
    let mut b = vec![1];
    b.extend(u32s(&[2]));
    b.extend(at(0, 5, 0));
    b.extend(u32s(&[12_000, 3, 4_500]));
    b.extend(at(1, 5, 0));
    b.extend(u32s(&[12_000, 0, 0]));
    b
}

/// 两格标签：(1,2,3) 是 5 号，(-4,0,7) 是 9 号。
fn tags_v1() -> Vec<u8> {
    let mut b = vec![1];
    b.extend(u32s(&[2]));
    b.extend(at(-4, 0, 7));
    b.extend(9u16.to_le_bytes());
    b.extend(at(1, 2, 3));
    b.extend(5u16.to_le_bytes());
    b
}

/// 5 号标签的外观：名称“铜线”、图标 3、颜色 2。
const LOOKS_V1: [u8; 19] = [
    1, 1, 0, 0, 0, 5, 0, 6, 233, 147, 156, 231, 186, 191, 1, 3, 0, 1, 2,
];

/// 箭头：(0,0,0) 指向 (1,0,0)。
fn arrows_v1() -> Vec<u8> {
    let mut b = vec![1];
    b.extend(u32s(&[1]));
    b.extend([at(0, 0, 0), at(1, 0, 0)].concat());
    b
}

fn registry() -> Registry {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    reg
}

fn put(store: &mut MemoryStore, domain: &str, bytes: &[u8]) {
    store.write_state(domain, bytes).unwrap();
}

fn chest_total(c: &mut Containers, world: &World, x: Coord, y: Coord, z: Coord) -> Option<u32> {
    c.chest_at(world, BlockPos::new(x, y, z))
        .map(|c| c.read().unwrap_or_else(|e| e.into_inner()).total())
}

#[test]
fn an_old_chest_save_loads_with_every_item_in_place() {
    let reg = registry();
    let world = World::new();
    for (name, bytes, expect) in [
        ("v1", chests_v1(), vec![((1, 2, 3), 76)]),
        ("v2", chests_v2(), vec![((1, 2, 3), 12), ((10, 0, 0), 3)]),
    ] {
        let mut store = MemoryStore::default();
        put(&mut store, "chests", &bytes);
        let mut c = Containers::new(&reg, 64);
        assert_eq!(c.load_state(&mut store), Vec::<String>::new(), "{name}");
        for ((x, y, z), total) in expect {
            assert_eq!(chest_total(&mut c, &world, x, y, z), Some(total), "{name}");
        }
    }
    // 版本 1 的箱子是 27 格，物品在原来的格子里。
    let mut store = MemoryStore::default();
    put(&mut store, "chests", &chests_v1());
    let mut c = Containers::new(&reg, 64);
    c.load_state(&mut store);
    let chest = c.chest_at(&world, BlockPos::new(1, 2, 3)).unwrap();
    let chest = chest.read().unwrap();
    assert_eq!(chest.slots().len(), 27);
    assert_eq!(chest.slots()[0], Some(Stack { item: 7, count: 12 }));
    assert_eq!(chest.slots()[5], Some(Stack { item: 8, count: 64 }));
}

#[test]
fn an_old_tank_save_keeps_capacity_fluid_and_amount() {
    let reg = registry();
    // 储罐只认世界里的储罐方块，所以先把两格放成储罐。
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    let tank = reg.lookup("base:tank").unwrap();
    for x in [0, 1] {
        world.set_block(BlockPos::new(x, 5, 0), tank);
    }
    let mut store = MemoryStore::default();
    put(&mut store, "tanks", &tanks_v1());
    let mut c = Containers::new(&reg, 64);
    assert!(c.load_state(&mut store).is_empty());
    let a = c.tanks().tank_at(&world, BlockPos::new(0, 5, 0)).unwrap();
    assert_eq!(a.read().unwrap().contents(), Some((3, 4_500)));
    assert_eq!(a.read().unwrap().capacity(), 12_000);
    let b = c.tanks().tank_at(&world, BlockPos::new(1, 5, 0)).unwrap();
    assert_eq!(b.read().unwrap().contents(), None);
    assert_eq!(b.read().unwrap().capacity(), 12_000);
}

#[test]
fn old_tags_looks_and_arrows_load_and_a_broken_domain_changes_only_itself() {
    let reg = registry();
    let mut store = MemoryStore::default();
    put(&mut store, "conduit-tags", &tags_v1());
    put(&mut store, "conduit-looks", &LOOKS_V1);
    put(&mut store, "conduit-arrows", &arrows_v1());
    let mut c = Conduits::new(&reg);
    assert!(c.load_state(&mut store).is_empty());
    assert_eq!(c.tags().tag_at(BlockPos::new(1, 2, 3)), 5);
    assert_eq!(c.tags().tag_at(BlockPos::new(-4, 0, 7)), 9);
    let look = c.looks().get(5).unwrap();
    assert_eq!(
        (look.name.as_str(), look.icon, look.color),
        ("铜线", Some(3), Some(2))
    );
    assert_eq!(
        c.arrows().get(BlockPos::new(0, 0, 0)),
        Some(BlockPos::new(1, 0, 0))
    );

    // 标签域被截断：报告一次，标签保持原样，外观和箭头照常读。
    let mut store = MemoryStore::default();
    put(&mut store, "conduit-tags", &tags_v1()[..10]);
    put(&mut store, "conduit-looks", &LOOKS_V1);
    let mut c = Conduits::new(&reg);
    let problems = c.load_state(&mut store);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert_eq!(c.tags().tag_at(BlockPos::new(1, 2, 3)), 0);
    assert!(c.looks().get(5).is_some());
}

/// 一份操作：箱子 A 里有 24 个物品，经三段普通传送带送到箱子 B。
const OPS: [&str; 4] = [
    "chest_add 0 0 0 8 64",
    "chest_add 3 0 0 8 64",
    "chest_put 0 0 0 1 24",
    "link_belt 0 0 0 3 0 0 3 0",
];

fn module_world(tick_ms: u32) -> RtWorld {
    ModuleSet::new()
        .add(LogisticsModule)
        .build(WorldConfig {
            threads: 1,
            tick_ms,
            ..WorldConfig::default()
        })
        .unwrap()
}

fn run_ops(w: &mut RtWorld) {
    for (i, op) in OPS.iter().enumerate() {
        let c = RawCmd {
            target: LOGISTICS_ID.into(),
            player: 1,
            op: i as u64,
            expected_revision: w.revision(LOGISTICS_ID).unwrap(),
            payload: op.as_bytes().to_vec(),
        };
        w.submit(c).unwrap();
    }
}

/// 迁移前的做法：直接用物流库的线推进。返回每 250 毫秒一次的（A、B、在途）。
fn before(step_ms: u64) -> Vec<(u64, u64, u64)> {
    let mut a = Chest::new(8, 64);
    let mut b = Chest::new(8, 64);
    a.give(Stack { item: 1, count: 24 });
    let mut line = Line::new(vec![Segment::NORMAL; 3]);
    // 模块在命令生效的那一刻就让线取第一批货，旧路径也先推进零毫秒。
    line.advance(0, &mut a, &mut b);
    let mut out = Vec::new();
    for t in (0..12_000u64).step_by(step_ms as usize) {
        if t % 250 == 0 {
            out.push((
                u64::from(a.total()),
                u64::from(b.total()),
                u64::from(line.in_transit()),
            ));
        }
        line.advance(step_ms, &mut a, &mut b);
    }
    out
}

/// 迁移后：同一份操作走模块命令，同样每 250 毫秒读一次快照。
fn after(tick_ms: u32) -> Vec<(u64, u64, u64)> {
    let mut w = module_world(tick_ms);
    run_ops(&mut w);
    let mut out = Vec::new();
    for _ in 0..(12_000 / 250) {
        let s: &LogisticsSnapshot = w.snapshot().unwrap().1;
        out.push((
            u64::from(s.chests[0].total),
            u64::from(s.chests[1].total),
            s.items_in_transit,
        ));
        w.advance(250).unwrap();
    }
    out
}

#[test]
fn the_same_operations_give_the_same_stock_before_and_after_the_move() {
    let old = before(50);
    assert_eq!(old, before(250), "旧路径与步长无关");
    assert_eq!(old[0], (20, 0, 4), "第一批 4 件在 0 毫秒就进了线");
    assert_eq!(old.last().map(|r| r.1), Some(24), "货全部送到");
    assert!(old.iter().all(|r| r.0 + r.1 + r.2 == 24), "守恒");
    for tick in [10, 50, 1000] {
        assert_eq!(after(tick), old, "tick = {tick}");
    }
}
