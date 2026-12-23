//! A panel on a cable charging a battery over one day, by hand-derived numbers.

use mw_machine::*;
use mw_power::*;
use mw_world::{
    coord, BlockDef, BlockId, BlockPos, Chunk, ChunkPos, Registry, World, AIR, CHUNK_SIZE,
};

fn setup(roof: bool) -> (Factory, usize) {
    let (f, store, ..) = site(roof, 1);
    (f, store)
}

fn site(roof: bool, length: i32) -> (Factory, usize, World, BlockId, BlockId) {
    let mut reg = Registry::new();
    let panel = reg
        .register(BlockDef::solid("base:solar_panel_t1", 1))
        .unwrap();
    let wire = reg.register(BlockDef::solid("base:cable", 2)).unwrap();
    let bank = reg.register(BlockDef::solid("base:battery", 3)).unwrap();
    let stone = reg.register(BlockDef::solid("base:stone", 4)).unwrap();
    let mut world = World::new();
    for x in 0..=(length + 1) / CHUNK_SIZE {
        world.insert_chunk(ChunkPos::new(coord(x), 0, 0), Chunk::filled(AIR));
    }
    world.drain_events();
    let mut f = Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(GreedyAllocator),
    ));
    f.cables.register(
        wire,
        CableKind {
            rated_tier: 1,
            capacity: 60,
        },
    );
    f.power.register_generator(
        panel,
        GeneratorKind {
            tier: 1,
            width: 1,
            max_output: 6,
            priority: 1,
            fuel: None,
            free: Some(FreeModel::Sun),
        },
    );
    f.power.register_storage(
        bank,
        StorageKind {
            tier: 1,
            width: 1,
            capacity: 100_000_000,
            leak: 0,
            charge: ChargeMode::FreeOnly,
            priority: 2,
        },
    );
    let at = |x| BlockPos::new(x, 1, 1);
    world.set_block(at(0), panel);
    for x in 1..=length {
        world.set_block(at(coord(x)), wire);
    }
    world.set_block(at(coord(length + 1)), bank);
    if roof {
        world.set_block(BlockPos::new(0, 5, 1), stone);
    }
    let events = world.drain_events();
    f.on_events(&world, &events);
    let store = f.power.store_at(at(coord(length + 1))).unwrap();
    (f, store, world, wire, stone)
}

#[test]
fn the_sun_curve_has_the_four_phases() {
    assert_eq!(sun_permille(0), 0);
    assert_eq!(sun_permille(60_000), 500);
    assert_eq!(sun_permille(120_000), 1000);
    assert_eq!(sun_permille(599_999), 1000);
    assert_eq!(sun_permille(660_000), 500);
    assert_eq!(sun_permille(720_000), 0);
    assert_eq!(sun_permille(1_199_999), 0);
    assert_eq!(sun_permille(DAY_MS + 60_000), 500);
}

#[test]
fn a_panel_stores_the_daytime_energy_and_slicing_does_not_matter() {
    // Whole units per second, summed by hand over the day: the rise 296 (6 x
    // floor(s x 1000 / 120) / 1000 for s in 0..120), the plateau 480 s at 6 (2,880),
    // the fall 302 (the same on 720 - s for s in 600..720).
    let want = (296 + 2_880 + 302) * 1000;
    let (mut a, sa) = setup(false);
    a.tick_to(DAY_MS).unwrap();
    assert_eq!(a.plant.grid().stored(sa), want);
    let (mut b, sb) = setup(false);
    let mut t = 0;
    while t < DAY_MS {
        t = (t + 7_321).min(DAY_MS);
        b.tick_to(t).unwrap();
    }
    assert_eq!(b.plant.grid().stored(sb), want);
}

#[test]
fn a_roof_over_the_panel_stops_it() {
    let (mut f, store) = setup(true);
    f.tick_to(DAY_MS).unwrap();
    assert_eq!(f.plant.grid().stored(store), 0);
}

fn apply(f: &mut Factory, world: &mut World) {
    let events = world.drain_events();
    assert!(f.on_events(world, &events).is_empty());
}

#[test]
fn power_flows_through_unloaded_chunks_until_an_actual_cut() {
    let (mut f, store, mut world, wire, _) = site(false, 2 * CHUNK_SIZE);
    f.tick_to(120_000).unwrap();
    let before = f.plant.grid().stored(store);
    let cable = BlockPos::new(coord(CHUNK_SIZE + 1), 1, 1);
    let c = cable.chunk();
    let mut line = world.remove_chunk(c).unwrap();
    apply(&mut f, &mut world);
    f.tick_to(121_000).unwrap();
    assert_eq!(f.plant.grid().stored(store), before + 6_000);

    // Move one wire in the saved chunk: unchanged count, new position,
    // no BlockChanged for the gap on reload.
    let spare = cable.offset([0, 0, 2]);
    assert_eq!(line.set(cable.local(), AIR), wire);
    line.set(spare.local(), wire);
    world.insert_chunk(c, line);
    apply(&mut f, &mut world);
    assert_eq!(f.cable_node(cable), None);
    assert!(f.cable_node(spare).is_some());
    f.tick_to(122_000).unwrap();
    assert_eq!(f.plant.grid().stored(store), before + 6_000);

    // A repair immediately followed by unloading still takes effect.
    world.set_block(cable, wire);
    world.set_block(spare, AIR);
    let loaded: Vec<_> = world.loaded().collect();
    for chunk in loaded {
        world.remove_chunk(chunk).unwrap();
    }
    apply(&mut f, &mut world);
    assert_eq!(world.loaded_count(), 0);
    f.tick_to(123_000).unwrap();
    assert_eq!(f.plant.grid().stored(store), before + 12_000);
}

#[test]
fn lower_edits_and_other_loads_cannot_erase_an_unloaded_roof() {
    let (mut f, store, mut world, _, stone) = site(true, 1);
    let top = BlockPos::new(0, 65, 1); // Last of the 64 cells above the panel.
    let mut roof = Chunk::default();
    roof.set(top.local(), stone);
    world.insert_chunk(top.chunk(), roof);
    apply(&mut f, &mut world);
    let mut roof = world.remove_chunk(top.chunk()).unwrap();
    world.insert_chunk(ChunkPos::new(3, 4, 0), Chunk::default());
    world.insert_chunk(ChunkPos::new(0, 1, 0), Chunk::default());
    world.set_block(BlockPos::new(0, 5, 1), AIR);
    apply(&mut f, &mut world);
    f.tick_to(120_000).unwrap();
    assert_eq!(f.plant.grid().stored(store), 0);

    // Re-read precisely the returned height slice. Cell 65 above the panel
    // must not cast a shadow, even though it is in the same chunk.
    roof.set(top.local(), AIR);
    roof.set(top.offset([0, 1, 0]).local(), stone);
    world.insert_chunk(top.chunk(), roof);
    apply(&mut f, &mut world);
    f.tick_to(121_000).unwrap();
    assert_eq!(f.plant.grid().stored(store), 6_000);
}

#[test]
fn a_roof_edit_before_evicting_the_chunk_is_still_observed() {
    let (mut f, store, mut world, _, stone) = site(false, 1);
    let top = BlockPos::new(0, 17, 1);
    world.insert_chunk(top.chunk(), Chunk::default());
    world.set_block(top, stone);
    world.remove_chunk(top.chunk()).unwrap();
    apply(&mut f, &mut world);
    f.tick_to(120_000).unwrap();
    assert_eq!(f.plant.grid().stored(store), 0);
}

#[test]
fn cold_rebuild_preserves_live_machine_and_mixed_terminal_order() {
    use mw_world::BlockAccess;
    let (mut f, _, mut world, wire, _) = site(false, 1);
    let at = |x| BlockPos::new(x, 1, 1);
    let panel = world.block(at(0)).unwrap();
    let bank = world.block(at(2)).unwrap();
    let press = BlockId(200);
    f.machines.register(
        press,
        MachineKind {
            tier: 1,
            slots: 1,
            width: 1,
            input_cap: 10,
            output_cap: 10,
            tanks_in: vec![],
            tanks_out: vec![],
        },
    );
    for (x, id) in [
        (9, press),
        (11, panel),
        (14, press),
        (3, bank),
        (6, press),
        (10, wire),
        (5, wire),
    ] {
        world.set_block(at(x), id);
    }
    apply(&mut f, &mut world);

    // Detach and reattach an early machine and source. Both move to the
    // end of their group. Extra host terminals must never become cells.
    for (x, id) in [(9, AIR), (0, AIR), (9, press), (0, panel)] {
        world.set_block(at(x), id);
    }
    let events = world.drain_events();
    assert_eq!(f.on_events(&world, &events).len(), 1);
    f.set_extra_terminals(&[at(15)]);
    world.remove_chunk(at(0).chunk()).unwrap();
    apply(&mut f, &mut world);
    assert_eq!(
        f.resident_cells().map(|(pos, _)| pos).collect::<Vec<_>>(),
        [14, 6, 9, 2, 11, 3, 0, 1, 5, 10].map(at)
    );
}

#[test]
fn only_registered_panels_accept_a_saved_shade_and_future_edits_override_it() {
    let (mut f, store, mut world, _, _) = site(true, 1);
    let panel = BlockPos::new(0, 1, 1);
    let roof = BlockPos::new(0, 5, 1);
    let battery = BlockPos::new(2, 1, 1);
    assert_eq!(f.panel_shade(panel), Some(1 << 3));
    f.restore_panel_shade(battery, u64::MAX);
    assert_eq!(f.panel_shade(battery), None);

    f.restore_panel_shade(panel, (1 << 63) | (1 << 3));
    world.set_block(roof, AIR);
    apply(&mut f, &mut world);
    assert_eq!(f.panel_shade(panel), Some(1 << 63));
    f.tick_to(120_000).unwrap();
    assert_eq!(f.plant.grid().stored(store), 0);
    f.restore_panel_shade(panel, 0);
    f.tick_to(121_000).unwrap();
    assert_eq!(f.plant.grid().stored(store), 6_000);

    world.set_block(panel, AIR);
    apply(&mut f, &mut world);
    f.restore_panel_shade(panel, u64::MAX);
    assert_eq!(f.panel_shade(panel), None);
}

#[test]
fn a_constant_source_gives_its_maximum_day_and_night_under_a_roof() {
    // 恒定源：每秒 6 单位，不看昼夜也不看屋顶；十秒 60 单位 = 60,000 毫单位，与切片无关。
    let (mut f, store, mut world, ..) = site(true, 1);
    let panel = mw_world::BlockAccess::block(&world, BlockPos::new(0, 1, 1)).unwrap();
    f.power.register_generator(
        panel,
        GeneratorKind {
            tier: 1,
            width: 1,
            max_output: 6,
            priority: 1,
            fuel: None,
            free: Some(FreeModel::Constant),
        },
    );
    // 重新放置以登记新规格。
    world.set_block(BlockPos::new(0, 1, 1), AIR);
    apply(&mut f, &mut world);
    world.set_block(BlockPos::new(0, 1, 1), panel);
    apply(&mut f, &mut world);
    f.tick_to(3_000).unwrap();
    f.tick_to(10_000).unwrap();
    assert_eq!(f.plant.grid().stored(store), 60_000);
}
