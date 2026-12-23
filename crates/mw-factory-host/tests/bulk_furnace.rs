//! 并行熔炉（单机与服务端共用 `FactoryState`）：炉膛段一批吞下多份，工时与一份相同；
//! 缺加料塔、出锭段或柜子时不开工。

use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

/// 炉膛段的主格：正面底下正中。
const HEARTH: BlockPos = BlockPos::new(10, 4, 8);
/// 从东到西贴着炉膛摆的加料塔、出锭段，和背后的两只柜子。
const PARTS: [(BlockPos, &str); 4] = [
    (BlockPos::new(15, 4, 8), "bulk_hopper"),
    (BlockPos::new(21, 4, 8), "bulk_tap"),
    (BlockPos::new(9, 4, 14), "plant_control:south"),
    (BlockPos::new(12, 4, 14), "plant_power:south"),
];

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
        for x in 0..2 {
            world.insert_chunk(ChunkPos::new(x, 0, 0), Chunk::filled(AIR));
        }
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

    fn id(&self, key: &str) -> mw_items::ItemId {
        self.state.industry.items().id(key).unwrap()
    }
}

/// 锡矿熔锭每份 1 出 1、4 秒、不耗电。一型一批 4096 份，10000 块矿分 4096、4096、1808 三批。
#[test]
fn a_hearth_waits_for_its_parts_then_smelts_whole_batches() {
    let mut s = Site::new();
    s.put(HEARTH, "bulk_furnace_t1");
    s.flush();
    let (ore, ingot) = (s.id("tin_ore"), s.id("ingot_tin"));
    let industry = &mut s.state.industry;
    industry.with_machine(HEARTH, |m| m.input.insert(ore.0, 10_000));
    let out = |s: &Site| {
        let read = |m: &mw_machine::Machine| m.output.count(ingot.0);
        s.state.industry.read_machine(HEARTH, read).unwrap()
    };
    for (i, (at, name)) in PARTS.into_iter().enumerate() {
        for _ in 0..6 {
            s.state.advance(1000).unwrap();
        }
        assert_eq!(out(&s), 0, "只摆了 {i} 件配套");
        s.put(at, name);
        s.flush();
    }
    let control = s.state.plant_piece(PARTS[2].0).unwrap();
    assert!(control.lacking.is_empty() && control.stations == 1);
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
