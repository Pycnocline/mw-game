//! 电力设备的外观状态：变压器两边都接上电缆才算在用，占好几格的变压器任意一格都能接。

use mw_factory_host::{FactoryState, Motion};
use mw_world::{body, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const HOME: BlockPos = BlockPos::new(6, 4, 8);

struct Yard {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: mw_mod_logistics::site::Containers,
}

impl Yard {
    fn new() -> Self {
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
        let chests = mw_mod_logistics::site::Containers::new(&reg, 64);
        Self {
            reg,
            world,
            state,
            chests,
        }
    }

    /// 放一格，`turn` 是朝向，再像宿主那样收拾占位格。
    fn put(&mut self, at: BlockPos, name: &str, turn: u32) {
        let id = self.reg.lookup(name).unwrap_or(AIR);
        let id = mw_world::BlockId(id.0 + turn);
        self.world.set_block_with(at, id, &self.reg);
        loop {
            let events = self.world.drain_events();
            if events.is_empty() {
                break;
            }
            body::mend(&mut self.world, &self.reg, &events);
            self.state.on_events(&self.world, &events, &mut self.chests);
        }
    }

    /// 变压器占的全部格子，主格在前。
    fn cells(&self, block: &str, turn: u32) -> Vec<BlockPos> {
        let id = mw_world::BlockId(self.reg.lookup(block).unwrap().0 + turn);
        let Some(mw_world::Body::Home(cells)) = self.reg.body(id) else {
            return vec![HOME];
        };
        let others = cells.iter().map(|c| HOME.offset(c.at));
        std::iter::once(HOME).chain(others).collect()
    }
}

#[test]
fn a_transformer_runs_once_both_sides_are_wired() {
    for (block, tier) in [("base:transformer_t1", 1), ("base:transformer_t3", 3)] {
        for turn in 0..4 {
            let mut yard = Yard::new();
            yard.put(HOME, block, turn);
            assert_eq!(yard.state.motion(HOME), Motion::Idle);
            let cells = yard.cells(block, turn);
            let (east, west) = (
                cells.iter().max_by_key(|p| p.x).unwrap().offset([1, 0, 0]),
                cells.iter().min_by_key(|p| p.x).unwrap().offset([-1, 0, 0]),
            );
            yard.put(east, &format!("base:cable_t{tier}"), 0);
            assert_eq!(yard.state.motion(HOME), Motion::Idle, "只接了一边");
            yard.put(west, &format!("base:cable_t{}", tier - 1), 0);
            assert_eq!(yard.state.motion(HOME), Motion::Run, "{block} 朝向 {turn}");
            yard.put(west, "", 0);
            assert_eq!(yard.state.motion(HOME), Motion::Idle, "拆掉一边就停");
        }
    }
}

#[test]
fn a_steam_engine_turns_while_something_uses_its_power() {
    let mut yard = Yard::new();
    let (engine, mill) = (HOME, HOME.offset([2, 0, 0]));
    yard.put(engine, "base:steam_engine_t1", 1);
    yard.put(HOME.offset([1, 0, 0]), "base:cable_t1", 0);
    yard.put(mill, "base:crusher", 0);
    let industry = &mut yard.state.industry;
    let steam = industry.shop.fluid_id("steam").unwrap();
    let ore = industry.items().id("copper_ore").unwrap().0;
    let fill = |m: &mut mw_machine::Machine| {
        m.tanks_in[0].write().unwrap().fill(steam, 2_000).unwrap();
    };
    industry.with_machine(engine, fill).unwrap();
    for _ in 0..4 {
        yard.state.advance(50).unwrap();
    }
    assert_eq!(yard.state.motion(engine), Motion::Idle, "没有机器用电");
    let feed = |m: &mut mw_machine::Machine| m.input.insert(ore, 8);
    assert_eq!(yard.state.industry.with_machine(mill, feed), Some(8));
    for _ in 0..20 {
        yard.state.advance(50).unwrap();
    }
    assert_eq!(yard.state.motion(mill), Motion::Run);
    assert_eq!(yard.state.motion(engine), Motion::Run);
}
