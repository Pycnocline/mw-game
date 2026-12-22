//! 储能塔远行（#1823）：塔所在区块卸载后照常充电，往返不多占电网槽位，且塔占到的区块算进常驻。
//!
//! 手算：免费电源每秒 1000，100 秒 100000，走开 50 秒后应为 150000。

use mw_factory_host::FactoryState;
use mw_machine::{SiteKind, SiteSpec};
use mw_mod_logistics::site::Containers;
use mw_power::SourceKind;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

/// 层向上、口和电缆向下都在同一个区块里。
const CORE: BlockPos = BlockPos::new(8, 4, 8);
const SOURCE: [i32; 3] = [0, -3, 0];

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
}

impl Site {
    fn open() -> Self {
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
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.insert_chunk(ChunkPos::new(2, 0, 0), Chunk::filled(AIR));
        world.drain_events();
        let chests = Containers::new(&reg, 64);
        Self {
            reg,
            world,
            state,
            chests,
        }
    }

    fn put(&mut self, d: [i32; 3], name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(CORE.offset(d), id);
    }

    fn flush(&mut self) {
        let events = self.world.drain_events();
        assert!(self
            .state
            .on_events(&self.world, &events, &mut self.chests)
            .is_empty());
    }

    /// 两层塔接五档口、电缆和免费电源。
    fn build(&mut self) {
        let spec = SiteSpec {
            tier: 5,
            width: 1,
            priority: 0,
            kind: SiteKind::Source {
                kind: SourceKind::Free,
                max_output: 1000,
            },
        };
        let f = &mut self.state.industry.shop.factory;
        f.set_site_terminals_for("test", &[(CORE.offset(SOURCE), spec)]);
        self.put([0, -2, 0], "cable_t5");
        self.put([0, 0, 0], "vault_core");
        for d in [[1, 0, 1], [1, 0, -1], [-1, 0, 1], [-1, 0, -1]] {
            self.put(d, "vault_shell");
        }
        for d in [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]] {
            self.put(d, "vault_stabilizer");
        }
        for n in 1..=2 {
            self.put([0, n, 0], &format!("vault_layer_t{n}"));
        }
        self.put([0, -1, 0], "vault_port_t5");
        self.flush();
        let f = &mut self.state.industry.shop.factory;
        let i = f.power.site_source(CORE.offset(SOURCE)).unwrap();
        f.plant.grid_mut().set_free_output(i, 1000);
    }

    fn run(&mut self, seconds: u64) {
        for _ in 0..seconds {
            self.state.advance(1000).unwrap();
        }
    }

    fn stored(&self) -> u64 {
        let f = &self.state.industry.shop.factory;
        self.state.vault_towers.reading(f, CORE).unwrap().stored
    }

    fn slots(&self) -> usize {
        self.state
            .industry
            .shop
            .factory
            .plant
            .grid()
            .spec()
            .stores
            .len()
    }

    fn away_and_back(&mut self, seconds: u64) {
        let chunk = self.world.remove_chunk(CORE.chunk()).unwrap();
        self.flush();
        // 走开后别处照常有方块改动，每次改动都会让站点复检。
        let other = BlockPos::new(40, 4, 8);
        let stone = self.reg.lookup("base:cable_t5").unwrap();
        self.world.set_block(other, stone);
        self.world.set_block(other, AIR);
        self.flush();
        self.run(seconds);
        self.world.insert_chunk(CORE.chunk(), chunk);
        self.flush();
    }
}

#[test]
fn an_unloaded_tower_keeps_charging_without_piling_up_slots() {
    let mut s = Site::open();
    s.build();
    s.run(100);
    let before = s.slots();
    s.away_and_back(50);
    assert_eq!(s.stored(), 150_000);
    for _ in 0..64 {
        s.away_and_back(0);
    }
    assert_eq!(s.slots(), before);
    assert_eq!(s.stored(), 150_000);
}

#[test]
fn chunks_holding_only_tower_parts_count_as_factory_chunks() {
    let mut s = Site::open();
    s.put([0, 0, 0], "vault_core");
    let found = s.state.factory_chunks(&s.world, &|_| false);
    assert!(found.contains(&CORE.chunk()));
}
