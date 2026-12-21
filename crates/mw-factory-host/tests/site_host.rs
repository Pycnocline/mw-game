//! 站点宿主：方块放下建站点、拆除退站点、按游戏毫秒推进、存档读回。
//! 用一个每整秒加一的计数站点验证，期望值手算：
//! 推进 3500 毫秒经过整秒 1、2、3 共 3 次；加 5 得 8；读回后再推进 500 毫秒到 4000，再加 1 得 9。

use mw_factory_host::{SiteBinding, SiteHost};
use mw_runtime::sites::{next_second, parse, Site, SiteViews, Sites};
use mw_runtime::{BuildError, Builder, MemoryStore, Module, ModuleSet, StateStore};
use mw_world::{BlockDef, BlockId, BlockPos, Chunk, ChunkPos, Registry, World, WorldEvent, AIR};
use std::num::NonZeroU64;

#[derive(Clone)]
struct Counter(u64);

impl Site for Counter {
    const ID: &'static str = "base:test_counter";
    type View = u64;
    fn place(_: &[&str]) -> Result<Self, String> {
        Ok(Self(0))
    }
    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("add", [n]) => self.0 += parse::<u64>(n)?,
            _ => return Err("不认识的操作".into()),
        }
        Ok(Vec::new())
    }
    fn delay_ms(&self, now: u64) -> Option<NonZeroU64> {
        next_second(now)
    }
    fn advance(&mut self, from: u64, to: u64, _: u64) -> bool {
        self.0 += to / 1000 - from / 1000;
        true
    }
    fn view(&self) -> u64 {
        self.0
    }
    fn encode(&self) -> Vec<u8> {
        self.0.to_le_bytes().to_vec()
    }
    fn decode(b: &[u8]) -> Result<Self, String> {
        Ok(Self(u64::from_le_bytes(
            b.try_into().map_err(|_| "长度错误")?,
        )))
    }
}

struct CounterModule;
impl Module for CounterModule {
    fn id(&self) -> &'static str {
        Counter::ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(Sites::<Counter>::new(b.seed()))
    }
}

const POS: BlockPos = BlockPos::new(1, 2, 3);
const BINDING: SiteBinding = SiteBinding {
    block: "test:counter_block",
    target: Counter::ID,
    place_args: "",
};

fn host(reg: &Registry) -> SiteHost {
    let mut modules = ModuleSet::new();
    modules.add(CounterModule);
    SiteHost::new(&modules, &[BINDING], reg).unwrap()
}

fn count(h: &SiteHost) -> Option<u64> {
    let views = h.snapshot::<SiteViews<u64>>()?;
    views.get(&mw_runtime::BlockPos::new(1, 2, 3)).map(|v| **v)
}

fn changed(old: BlockId, new: BlockId) -> [WorldEvent; 1] {
    [WorldEvent::BlockChanged { pos: POS, old, new }]
}

#[test]
fn place_run_save_load_and_dismantle() {
    let mut reg = Registry::new();
    let block = reg.register(BlockDef::solid(BINDING.block, 0)).unwrap();
    let mut h = host(&reg);
    assert!(h.owns(block) && !h.owns(AIR));

    h.apply(&World::new(), &changed(AIR, block));
    h.advance(3500).unwrap();
    h.command(Counter::ID, "add", POS, "5").unwrap();
    assert_eq!(count(&h), Some(8));
    assert!(h.command(Counter::ID, "bogus", POS, "").is_err());

    let mut store = MemoryStore::default();
    h.save(&mut store).unwrap();
    let mut back = host(&reg);
    back.load(&mut store).unwrap();
    assert_eq!(count(&back), Some(8));
    back.advance(500).unwrap();
    assert_eq!(count(&back), Some(9));

    back.apply(&World::new(), &changed(block, AIR));
    assert_eq!(count(&back), None);
    assert!(back.command(Counter::ID, "add", POS, "1").is_err());
}

#[test]
fn unbound_blocks_and_missing_block_names_are_ignored() {
    let reg = Registry::new();
    // 方块表里没有绑定的方块：宿主照常建立，只是什么都不托管。
    let mut h = host(&reg);
    h.apply(&World::new(), &changed(AIR, AIR));
    h.advance(2000).unwrap();
    assert_eq!(count(&h), None);
}

#[test]
fn chunk_load_places_stations_for_blocks_already_in_the_world() {
    let mut reg = Registry::new();
    let block = reg.register(BlockDef::solid(BINDING.block, 0)).unwrap();
    let mut h = host(&reg);
    let mut world = World::new();
    let mut chunk = Chunk::filled(AIR);
    chunk.set(POS.local(), block);
    world.insert_chunk(ChunkPos::new(0, 0, 0), chunk);
    let events = world.drain_events();
    h.apply(&world, &events);
    h.advance(2000).unwrap();
    // 载入时补建，推进 2 个整秒；再载入一次不会重建（重建会清零）。
    assert_eq!(count(&h), Some(2));
    h.apply(&world, &events);
    assert_eq!(count(&h), Some(2));
}

#[test]
fn an_unreadable_domain_disables_the_host_and_leaves_the_store_untouched() {
    let mut reg = Registry::new();
    let block = reg.register(BlockDef::solid(BINDING.block, 0)).unwrap();
    let mut h = host(&reg);
    h.apply(&World::new(), &changed(AIR, block));
    h.command(Counter::ID, "add", POS, "5").unwrap();
    let mut store = MemoryStore::default();
    h.save(&mut store).unwrap();

    const DOMAIN: &str = "workshop_sites_test_counter";
    let good = store.read_state(DOMAIN).unwrap().unwrap();
    store.write_state(DOMAIN, b"broken").unwrap();
    let mut back = host(&reg);
    assert!(back.load(&mut store).is_err());

    // 停用后命令被拒，事件与推进不生效，连续两次写档都不动盘上的域。
    assert!(back.command(Counter::ID, "add", POS, "1").is_err());
    back.apply(&World::new(), &changed(AIR, block));
    back.advance(5000).unwrap();
    assert_eq!(count(&back), None);
    let meta = store.read_state("workshop_sites_runtime_meta").unwrap();
    back.save(&mut store).unwrap();
    back.save(&mut store).unwrap();
    assert_eq!(store.read_state(DOMAIN).unwrap().unwrap(), b"broken");
    assert_eq!(
        store.read_state("workshop_sites_runtime_meta").unwrap(),
        meta
    );

    // 数据恢复可读后原样读回。
    store.write_state(DOMAIN, &good).unwrap();
    let mut fixed = host(&reg);
    fixed.load(&mut store).unwrap();
    assert_eq!(count(&fixed), Some(5));
}
