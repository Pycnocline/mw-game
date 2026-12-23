//! 催化液链条第一步（单机与服务端共用 `FactoryState`）：调配器把前体加水调成同档催化液。
//!
//! 手算：一份前体加 1,000 毫升水，5 秒出 1,000 毫升催化液；六档前体出六档液，七档出七档。

use mw_factory_host::FactoryState;
use mw_machine::{Machine, SiteKind, SiteSpec};
use mw_mod_logistics::site::Containers;
use mw_power::SourceKind;
use mw_save::DirStore;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, WorldEvent, AIR};

const O: BlockPos = BlockPos::new(8, 4, 8);
const SOURCE: [i32; 3] = [2, 0, 0];
const CABLE: [i32; 3] = [1, 0, 0];

fn at(d: [i32; 3]) -> BlockPos {
    O.offset(d)
}

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
    single: bool,
}

impl Site {
    fn open(store: Option<&mut DirStore>) -> Self {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        mw_content::shard_extra::register_extra_blocks(
            &mut reg,
            mw_content::shard_items::ENDGAME_GROUPS,
        )
        .unwrap();
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, store).unwrap();
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.drain_events();
        let chests = Containers::new(&reg, 64);
        Self {
            reg,
            world,
            state,
            chests,
            single: false,
        }
    }

    fn flush(&mut self) {
        let events = self.world.drain_events();
        self.feed_events(&events);
    }

    fn feed_events(&mut self, events: &[WorldEvent]) {
        if self.single {
            self.state
                .on_events_with_chests(&self.world, events, events, &mut self.chests);
        } else {
            self.state.on_events(&self.world, events, &mut self.chests);
        }
    }

    fn put(&mut self, d: [i32; 3], name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(at(d), id);
    }

    fn source(&mut self) {
        let spec = SiteSpec {
            tier: 5,
            width: 1,
            priority: 0,
            kind: SiteKind::Source {
                kind: SourceKind::Free,
                max_output: 2430,
            },
        };
        let f = &mut self.state.industry.shop.factory;
        f.set_site_terminals_for("test", &[(at(SOURCE), spec)]);
    }

    fn power(&mut self, units: u64) {
        let f = &mut self.state.industry.shop.factory;
        let i = f.power.site_source(at(SOURCE)).unwrap();
        f.plant.grid_mut().set_free_output(i, units);
    }

    fn item(&self, key: &str) -> u32 {
        self.state.industry.items().id(key).unwrap().0
    }

    fn fluid(&self, key: &str) -> u32 {
        self.state.industry.shop.fluid_id(key).unwrap()
    }

    fn with<R>(&mut self, f: impl FnOnce(&mut Machine) -> R) -> R {
        self.state.industry.with_machine(at([0, 0, 0]), f).unwrap()
    }
}

#[test]
fn a_brewer_turns_each_precursor_into_the_same_tier_of_catalyst() {
    for tier in [6, 7] {
        let mut s = Site::open(None);
        s.source();
        s.put([0, 0, 0], "catalyst_brewer");
        s.put(CABLE, "cable_t5");
        s.flush();
        s.power(2430);
        let item = s.item(&format!("catalyst_precursor_t{tier}"));
        let water = s.fluid("water");
        let made = s.fluid(&format!("catalyst_fluid_t{tier}"));
        s.with(|m| {
            assert_eq!(m.input.insert(item, 1), 1);
            assert_eq!(
                m.tanks_in[0].write().unwrap().fill(water, 1000).unwrap(),
                1000
            );
        });
        for _ in 0..8 {
            s.state.advance(1000).unwrap();
        }
        let out = s.with(|m| m.tanks_out[0].read().unwrap().contents());
        assert_eq!(out.map(|c| (c.0, c.1)), Some((made, 1000)), "{tier} 档");
        assert_eq!(s.with(|m| m.input.count(item)), 0);
    }
}
