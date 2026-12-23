//! 小型蒸汽机：进汽口给蒸汽，能量口发电（单机与服务端共用 `FactoryState`）。
//!
//! 手算：每 4 毫升蒸汽换 1 单位（1,000 毫单位）。零档 10 单位/秒，一秒用汽 40 毫升；
//! 二档 90 单位/秒，一秒 360 毫升，但零档能量口只放得出 10 单位/秒。

use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_mod_powerplant::{PlantStatus, Stall};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const O: BlockPos = BlockPos::new(8, 6, 1);

struct Site {
    world: World,
    state: FactoryState,
}

impl Site {
    fn new(controller: &str, port: &str) -> Self {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.drain_events();
        let id = |name: &str| reg.lookup(&format!("base:{name}")).unwrap();
        world.set_block(O, id(controller));
        world.set_block(O.offset([0, 0, 1]), id("port_fluid_in_t1"));
        world.set_block(O.offset([1, 0, 0]), id(port));
        let mut site = Self { world, state };
        let events = site.world.drain_events();
        let mut chests = Containers::new(&reg, 64);
        assert!(site
            .state
            .on_events(&site.world, &events, &mut chests)
            .is_empty());
        assert_eq!(site.state.powerplants.count(), 1);
        // 第一次推进才接上口、开容量。
        site.state.advance(100).unwrap();
        site
    }

    fn inlet<R>(&mut self, f: impl FnOnce(&mut mw_machine::Machine) -> R) -> R {
        let pos = O.offset([0, 0, 1]);
        self.state.industry.with_machine(pos, f).unwrap()
    }

    fn steam(&mut self, ml: u32) {
        let steam = self.state.industry.shop.fluid_id("steam").unwrap();
        self.inlet(|m| m.tanks_in[0].write().unwrap().fill(steam, ml).unwrap());
    }

    fn held(&mut self) -> u32 {
        self.inlet(|m| {
            m.tanks_in[0]
                .read()
                .unwrap()
                .contents()
                .map_or(0, |(_, n)| n)
        })
    }

    fn run(&mut self, step_ms: u64, ms: u64) {
        for _ in 0..ms / step_ms {
            self.state.advance(step_ms).unwrap();
        }
    }

    fn buffered(&self) -> u64 {
        let grid = self.state.industry.shop.factory.plant.grid();
        (0..grid.spec().sources.len()).map(|i| grid.fuel(i)).sum()
    }
}

#[test]
fn each_tier_burns_steam_at_its_hand_computed_rate() {
    for (controller, port, ml_per_s) in [
        ("steam_engine_t0", "port_energy_t1", 40),
        ("steam_engine_t1", "port_energy_t1", 120),
        ("steam_engine_t2", "port_energy_t2", 360),
    ] {
        for step in [50, 500] {
            let mut s = Site::new(controller, port);
            s.steam(1_000);
            s.run(step, 1_000);
            assert_eq!(s.held(), 1_000 - ml_per_s, "{controller} 步长 {step}");
            assert_eq!(s.buffered(), u64::from(ml_per_s) * 250, "{controller}");
        }
    }
}

#[test]
fn without_steam_it_says_so() {
    let s = Site::new("steam_engine_t0", "port_energy_t1");
    assert_eq!(
        s.state.powerplants.status(O).unwrap(),
        PlantStatus::Idle(Some(Stall::NoSteam))
    );
}
