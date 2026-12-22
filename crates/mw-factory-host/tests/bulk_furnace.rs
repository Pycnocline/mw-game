//! 并行熔炉（单机与服务端共用 `FactoryState`）：结构成形时一批吞下多份，工时与一份相同。

use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const CONTROLLER: BlockPos = BlockPos::new(8, 4, 8);

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
}

impl Site {
    fn new() -> Self {
        let mut reg = Registry::new();
        mw_worldgen::palette::Palette::register(&mut reg).unwrap();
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
        world.drain_events();
        let chests = Containers::new(&reg, 64);
        Self {
            reg,
            world,
            state,
            chests,
        }
    }

    fn put(&mut self, pos: BlockPos, name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(pos, id);
    }

    fn flush(&mut self) {
        let events = self.world.drain_events();
        self.state.on_events(&self.world, &events, &mut self.chests);
    }

    fn casings(&mut self) {
        // 3×3×3 的方体，控制器在一面的底层正中。
        for x in -1..=1 {
            for y in 0..=2 {
                for z in 0..=2 {
                    if [x, y, z] != [0, 0, 0] {
                        self.put(CONTROLLER.offset([x, y, z]), "bulk_furnace_casing");
                    }
                }
            }
        }
    }

    fn id(&self, key: &str) -> mw_items::ItemId {
        self.state.industry.items().id(key).unwrap()
    }
}

#[test]
fn a_formed_furnace_reports_its_tier_size_and_an_unformed_one_does_not() {
    let mut s = Site::new();
    s.put(CONTROLLER, "bulk_furnace_t2");
    s.flush();
    assert_eq!(s.state.bulk_furnaces.runs(CONTROLLER), None);
    s.casings();
    s.flush();
    assert_eq!(s.state.bulk_furnaces.runs(CONTROLLER), Some(32_768));
    s.put(CONTROLLER.offset([1, 1, 1]), "stone");
    s.flush();
    assert_eq!(s.state.bulk_furnaces.runs(CONTROLLER), None);
}

/// 锡矿熔锭每份 1 出 1、4 秒、不耗电。一型一批 4096 份，10000 块矿分 4096、4096、1808 三批。
#[test]
fn a_formed_furnace_smelts_a_whole_batch_in_one_recipe_time() {
    let mut s = Site::new();
    s.put(CONTROLLER, "bulk_furnace_t1");
    s.casings();
    s.flush();
    let (ore, ingot) = (s.id("tin_ore"), s.id("ingot_tin"));
    let industry = &mut s.state.industry;
    industry.with_machine(CONTROLLER, |m| m.input.insert(ore.0, 10_000));
    let out = |s: &Site| {
        let read = |m: &mw_machine::Machine| m.output.count(ingot.0);
        s.state.industry.read_machine(CONTROLLER, read).unwrap()
    };
    let mut seen = Vec::new();
    for _ in 0..16 {
        s.state.advance(1000).unwrap();
        s.flush();
        if seen.last() != Some(&out(&s)) {
            seen.push(out(&s));
        }
    }
    assert_eq!(seen, [0, 4096, 8192, 10_000]);
}
