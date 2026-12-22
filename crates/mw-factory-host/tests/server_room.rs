//! 机房控制器产算力给研究系统。手算：二档机房一批耗 10 毫升蒸馏水出 8 点算力，
//! 100 毫升水恰好 10 批共 80 点，研究进度记 80_000 千分点；与推进步长无关。

use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_mod_research::{ResearchModule, ResearchSnapshot, RESEARCH_ID};
use mw_runtime::ModuleSet;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const ROOM: BlockPos = BlockPos::new(4, 1, 4);

fn progress_after(step_ms: u64) -> u64 {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
    }
    let (items, recipes) = mw_content::default_items().unwrap();
    let (mut state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
    let mut modules = ModuleSet::new();
    modules.add(ResearchModule);
    state.install_sites(&modules, &[], &reg).unwrap();
    state.advance(200_000).unwrap();

    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    for (d, name) in [
        ([0, 0, 0], "server_room_controller_t2"),
        ([1, 0, 0], "cable_t2"),
        ([1, 0, 1], "solar_panel_t2"),
        ([1, 0, -1], "solar_panel_t2"),
        ([2, 0, 0], "solar_panel_t2"),
    ] {
        let id = reg.lookup(&format!("base:{name}")).unwrap();
        world.set_block(ROOM.offset(d), id);
    }
    let events = world.drain_events();
    let mut chests = Containers::new(&reg, 64);
    assert!(state.on_events(&world, &events, &mut chests).is_empty());

    let sites = state.sites.as_mut().unwrap();
    for text in [
        "tier_set 3",
        "material_add control_board_t1 1",
        "enqueue 1 research.press_t3",
    ] {
        sites.system_command(RESEARCH_ID, 1, text).unwrap();
    }
    let water = state.industry.shop.fluid_id("distilled_water").unwrap();
    state
        .industry
        .with_machine(ROOM, |m| {
            m.tanks_in[0].write().unwrap().fill(water, 100).unwrap();
        })
        .unwrap();
    for _ in 0..60_000 / step_ms {
        state.advance(step_ms).unwrap();
    }
    let sites = state.sites.as_ref().unwrap();
    let snapshot = sites.snapshot::<ResearchSnapshot>().unwrap();
    snapshot.active_jobs[0].progress_milli
}

#[test]
fn server_room_batches_feed_research_regardless_of_step_size() {
    assert_eq!(progress_after(50), 80_000);
    assert_eq!(progress_after(20_000), 80_000);
}

#[test]
fn a_sample_in_the_bench_starts_its_research_and_others_stay() {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
    }
    let (items, recipes) = mw_content::default_items().unwrap();
    let (mut state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
    let mut modules = ModuleSet::new();
    modules.add(ResearchModule);
    state.install_sites(&modules, &[], &reg).unwrap();

    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let bench = reg.lookup("base:research_bench_t3").unwrap();
    world.set_block(ROOM, bench);
    let events = world.drain_events();
    let mut chests = Containers::new(&reg, 64);
    state.on_events(&world, &events, &mut chests);

    let id = |state: &FactoryState, key: &str| state.industry.items().id(key).unwrap().0;
    // 组件流水线要先完成冲压工艺，它的样品（机壳）放进去用不上，应当留着。
    let (board, casing) = (id(&state, "control_board_t1"), id(&state, "casing_t1"));
    state
        .industry
        .with_machine(ROOM, |m| {
            m.input.insert(casing, 1);
            m.input.insert(board, 2);
        })
        .unwrap();
    state.advance(1000).unwrap();
    state.advance(1000).unwrap();

    let sites = state.sites.as_ref().unwrap();
    let view = sites.snapshot::<ResearchSnapshot>().unwrap();
    assert_eq!(view.active_jobs.len(), 1);
    assert_eq!(view.active_jobs[0].research, "research.press_t3");
    let left = state
        .industry
        .with_machine(ROOM, |m| (m.input.count(board), m.input.count(casing)))
        .unwrap();
    assert_eq!(left, (1, 1), "只取走一件控制板");
}
