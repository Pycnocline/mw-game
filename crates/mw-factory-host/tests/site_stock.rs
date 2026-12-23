//! 站点出货盘：站点做出的东西推进后进盘；窗口取出走工厂的取出差量，管线也能抽走；拆方块时掉落。
//! 期望值手算：站点开局有 10 件生鱼，盘里取 4 件后剩 6，接上管线后 6 件全部进箱子。

use mw_factory_host::{FactoryState, SiteBinding};
use mw_mod_logistics::site::Containers;
use mw_runtime::sites::world_link::Stocked;
use mw_runtime::sites::{parse, Site, Sites};
use mw_runtime::{BuildError, Builder, Module, ModuleSet};
use mw_world::{BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};
use std::num::NonZeroU64;

#[derive(Clone)]
struct Crate(u64);

#[derive(Clone)]
struct CrateView(u64);

impl Stocked for CrateView {
    fn stock(&self) -> Vec<(String, u64)> {
        vec![("fish_raw".into(), self.0)]
    }
    fn held(&self) -> Vec<(String, u64)> {
        vec![("fish_raw".into(), 3)]
    }
}

impl Site for Crate {
    const ID: &'static str = "base:test_crate";
    type View = CrateView;
    fn place(_: &[&str]) -> Result<Self, String> {
        Ok(Self(10))
    }
    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("unload", [_, n]) => self.0 -= parse::<u64>(n)?,
            _ => return Err("不认识的操作".into()),
        }
        Ok(Vec::new())
    }
    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        None
    }
    fn advance(&mut self, _: u64, _: u64, _: u64) -> bool {
        false
    }
    fn view(&self) -> CrateView {
        CrateView(self.0)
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

struct CrateModule;
impl Module for CrateModule {
    fn id(&self) -> &'static str {
        Crate::ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(Sites::<Crate>::new(b.seed()))
    }
}

fn at(x: i32) -> BlockPos {
    BlockPos::new(2 + x, 4, 8)
}

#[test]
fn produce_lands_in_the_tray_and_pipes_drain_it() {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(BlockDef::solid(name, 0)).unwrap();
    }
    reg.register(BlockDef::solid("test:crate", 0)).unwrap();
    let (items, recipes) = mw_content::default_items().unwrap();
    let fish = items.id("fish_raw");
    let (mut state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
    assert!(fish.is_some(), "测试需要生鱼物品");
    let mut modules = ModuleSet::new();
    modules.add(CrateModule);
    let binding = SiteBinding {
        block: "test:crate",
        target: Crate::ID,
        place_args: "",
    };
    state.install_sites(&modules, &[binding], &reg).unwrap();
    let sites = state.sites.as_mut().unwrap();
    sites.watch_stock::<CrateView>(Crate::ID);
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let mut chests = Containers::new(&reg, 64);
    let put = |world: &mut World, x, name: &str| {
        world.set_block(at(x), reg.lookup(name).unwrap());
    };
    let step = |state: &mut FactoryState, world: &mut World, chests: &mut Containers| {
        let events = world.drain_events();
        let dropped = state.on_events_with_chests(world, &events, &events, chests);
        state.advance_scheduled(1000, None, |_| {}).unwrap();
        dropped
    };
    put(&mut world, 0, "test:crate");
    step(&mut state, &mut world, &mut chests);
    assert_eq!(state.site_tray(at(0)), vec![("fish_raw".into(), 10)]);
    put(&mut world, 1, "base:pipe_t0");
    put(&mut world, 2, "base:chest");
    let events = world.drain_events();
    state.on_events_with_chests(&world, &events, &events, &mut chests);
    assert!(state.conduits.set_arrow(&world, at(1), at(2)));
    for _ in 0..30 {
        step(&mut state, &mut world, &mut chests);
    }
    assert!(state.site_tray(at(0)).is_empty());
    let chest = chests.chest_at(&world, at(2)).unwrap();
    let id = state.industry.items().id("fish_raw").unwrap().0;
    assert_eq!(chest.read().unwrap().count_of(id), 10);
    // 拆掉站点：还没出货的料掉出来。
    world.set_block(at(0), AIR);
    let dropped = step(&mut state, &mut world, &mut chests);
    assert!(
        dropped.iter().any(|d| d.items == vec![(id, 3)]),
        "{dropped:?}"
    );
}
