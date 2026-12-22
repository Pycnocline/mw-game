//! Cloud cover dims panels except where it never rains or snows.

use mw_machine::*;
use mw_power::*;
use mw_world::{BlockDef, BlockPos, Chunk, ChunkPos, Precipitation, Registry, World, AIR};
use std::sync::Arc;

/// Energy a lone panel stores over one day under the given weather.
fn day(precipitating: bool, kind: Precipitation) -> u64 {
    let mut reg = Registry::new();
    let panel = reg
        .register(BlockDef::solid("base:solar_panel_t1", 1))
        .unwrap();
    let bank = reg.register(BlockDef::solid("base:battery", 2)).unwrap();
    let wire = reg.register(BlockDef::solid("base:cable", 3)).unwrap();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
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
            max_output: 10,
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
    world.set_block(BlockPos::new(0, 1, 1), panel);
    world.set_block(BlockPos::new(1, 1, 1), wire);
    world.set_block(BlockPos::new(2, 1, 1), bank);
    let events = world.drain_events();
    f.on_events(&world, &events);
    f.set_weather(precipitating, Arc::new(move |_| kind));
    f.tick_to(DAY_MS).unwrap();
    let store = f.power.store_at(BlockPos::new(2, 1, 1)).unwrap();
    f.plant.grid().stored(store)
}

#[test]
fn rain_and_snow_dim_a_panel_but_dry_regions_stay_clear() {
    let clear = day(false, Precipitation::Rain);
    assert_eq!(day(true, Precipitation::None), clear);
    for kind in [Precipitation::Rain, Precipitation::Snow] {
        let dim = day(true, kind);
        // Two fifths of each second's output, less what integer division drops.
        assert!(dim * 5 <= clear * 2 && dim * 3 > clear, "{dim} {clear}");
    }
}
