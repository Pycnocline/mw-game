#![cfg(feature = "factory")]
//! 规则卡片设在分叉管网上：入口和分拣出口按规则放行，读档后按原文重算。

use mw_content::logistics_blocks::register_logistics_blocks;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_machine::register_machine_blocks;
use mw_play::{Conduits, Containers, Industry};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

struct Fx {
    reg: Registry,
    world: World,
    ind: Industry,
    cond: Conduits,
    cont: Containers,
}

const CHEST: BlockPos = BlockPos::new(0, 1, 1);
const ROOT: BlockPos = BlockPos::new(1, 1, 1);
const FORK: BlockPos = BlockPos::new(2, 1, 1);
const TO_A: BlockPos = BlockPos::new(3, 1, 1);
const A: BlockPos = BlockPos::new(4, 1, 1);
const B: BlockPos = BlockPos::new(2, 1, 3);

/// 箱子 → 根段管 `root` → 岔口 → 通 A 的管 `to_a` → 粉碎机 A；岔口另一边 → 管 → 粉碎机 B。
fn build(root: &str, to_a: &str) -> Fx {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_logistics_blocks(&mut reg).unwrap();
    let ind = Industry::new(&reg).unwrap();
    let cond = Conduits::new(&reg);
    let cont = Containers::new(&reg, 64);
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let mut fx = Fx {
        reg,
        world,
        ind,
        cond,
        cont,
    };
    let cells = [
        (CHEST, "base:chest"),
        (ROOT, root),
        (FORK, "base:pipe_t0"),
        (TO_A, to_a),
        (A, "base:crusher"),
        (BlockPos::new(2, 1, 2), "base:pipe_t0"),
        (B, "base:crusher"),
    ];
    for (p, name) in cells {
        let id = fx.reg.lookup(name).unwrap();
        fx.world.set_block(p, id);
    }
    fx.settle();
    assert_eq!(fx.ind.pipes().tree_count(), 1, "岔口管网建成一棵树");
    fx
}

impl Fx {
    fn settle(&mut self) {
        let events = self.world.drain_events();
        self.cond.on_events(&self.world, &events);
        let mut drops = self.cont.on_events(&self.world, &events);
        drops.extend(self.ind.apply_with_pipes(
            &self.world,
            &mut self.cond,
            &mut self.cont,
            &events,
        ));
        assert!(drops.is_empty());
    }

    fn id(&self, key: &str) -> u32 {
        self.ind.items().id(key).unwrap().0
    }

    fn run(&mut self, seconds: u32) {
        for _ in 0..seconds * 10 {
            self.ind.tick(0.1);
        }
    }

    fn give(&mut self, item: u32, count: u32) {
        let chest = self.cont.chest_at(&self.world, CHEST).unwrap();
        assert_eq!(chest.write().unwrap().give(Stack { item, count }), count);
    }

    fn chest_count(&mut self, item: u32) -> u32 {
        let chest = self.cont.chest_at(&self.world, CHEST).unwrap();
        let n = chest.read().unwrap().count_of(item);
        n
    }

    fn got(&mut self, at: BlockPos, item: u32) -> u32 {
        self.ind
            .with_machine(at, |mach| mach.input.count(item))
            .unwrap()
    }
}

#[test]
fn an_entry_rule_keeps_blocked_items_in_the_chest_and_survives_a_load() {
    // 黑名单“代号含 iron”：铁粉留在箱子里，铜粉照走。
    let mut fx = build("base:pipe_t0", "base:pipe_t0");
    let (copper, iron) = (fx.id("copper_dust"), fx.id("iron_dust"));
    let spec = "rule:in:black;all;key=iron";
    assert!(fx.ind.configurable(ROOT, spec));
    fx.ind.configure(ROOT, spec).unwrap();
    fx.settle();
    // 放行的物品远多于手动名单的 6 项上限；回显只给原文，不展开。
    assert_eq!(fx.ind.config_of(ROOT), ["filter:", spec]);
    assert!(fx.ind.pipe_filter(ROOT).is_empty());
    fx.give(copper, 8);
    fx.give(iron, 8);
    fx.run(40);
    assert_eq!(fx.got(A, copper) + fx.got(B, copper), 8);
    assert_eq!(fx.chest_count(iron), 8);

    let mut store = mw_runtime::MemoryStore::default();
    fx.ind.save_transit(&mut store).unwrap();
    let mut b = build("base:pipe_t0", "base:pipe_t0");
    b.ind.load_transit(&mut store).unwrap();
    b.settle();
    assert_eq!(b.ind.config_of(ROOT), ["filter:", spec]);
    b.give(copper, 4);
    b.give(iron, 4);
    b.run(40);
    assert_eq!(b.got(A, copper) + b.got(B, copper), 4);
    assert_eq!(b.chest_count(iron), 4);
}

#[test]
fn a_rule_matching_nothing_closes_the_entry_until_a_manual_list_replaces_it() {
    let mut fx = build("base:pipe_t0", "base:pipe_t0");
    let copper = fx.id("copper_dust");
    fx.ind.configure(ROOT, "rule:in:white;all").unwrap();
    fx.settle();
    fx.give(copper, 8);
    fx.run(40);
    assert_eq!(fx.chest_count(copper), 8, "什么都不放行");
    fx.ind.configure(ROOT, "filter:").unwrap();
    fx.settle();
    assert_eq!(fx.ind.config_of(ROOT), ["filter:"]);
    fx.run(40);
    assert_eq!(fx.got(A, copper) + fx.got(B, copper), 8);
}

#[test]
fn a_rule_on_a_sorter_exit_picks_what_goes_there() {
    // 出口 1 通 A：只列铜粉；铁粉没有出口列着它，走不设名单的 B。
    let mut fx = build("base:pipe_t0", "base:pipe_t0");
    let (copper, iron) = (fx.id("copper_dust"), fx.id("iron_dust"));
    let spec = "rule:1:white;any;item=copper_dust";
    fx.ind.configure(FORK, spec).unwrap();
    fx.settle();
    assert_eq!(fx.ind.config_of(FORK), ["filter:", spec]);
    fx.give(copper, 8);
    fx.give(iron, 8);
    fx.run(60);
    assert_eq!((fx.got(A, copper), fx.got(B, copper)), (8, 0));
    assert_eq!((fx.got(A, iron), fx.got(B, iron)), (0, 8));
}

#[test]
fn a_bad_rule_changes_nothing() {
    let mut fx = build("base:pipe_t0", "base:pipe_t0");
    assert!(!fx.ind.configurable(ROOT, "rule:in:white;all;colour=red"));
    assert!(fx.ind.configure(ROOT, "rule:9:white;all").is_err());
    assert!(fx.ind.configure(A, "rule:in:white;all").is_err());
    assert_eq!(fx.ind.config_of(ROOT), ["filter:"]);
}

#[test]
fn a_script_rule_on_the_entry_filters_and_is_recomputed_after_a_load() {
    let mut fx = build("base:pipe_t0", "base:pipe_t0");
    let (copper, iron) = (fx.id("copper_dust"), fx.id("iron_dust"));
    let spec = "rule:in:lua:function accept(item)\n  return item.key ~= \"iron_dust\"\nend";
    assert!(fx.ind.configurable(ROOT, spec));
    fx.ind.configure(ROOT, spec).unwrap();
    fx.settle();
    assert_eq!(fx.ind.config_of(ROOT), ["filter:", spec]);
    let mut store = mw_runtime::MemoryStore::default();
    fx.ind.save_transit(&mut store).unwrap();
    let mut b = build("base:pipe_t0", "base:pipe_t0");
    b.ind.load_transit(&mut store).unwrap();
    b.settle();
    assert_eq!(b.ind.config_of(ROOT), ["filter:", spec]);
    b.give(copper, 4);
    b.give(iron, 4);
    b.run(40);
    assert_eq!(b.got(A, copper) + b.got(B, copper), 4);
    assert_eq!(b.chest_count(iron), 4);
    assert!(!b.ind.configurable(ROOT, "rule:in:lua:while true do end"));
}
