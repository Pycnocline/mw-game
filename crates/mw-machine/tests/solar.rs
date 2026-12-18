//! A panel on a cable charging a battery over one day, by hand-derived numbers.

use mw_machine::*;
use mw_power::*;
use mw_world::{BlockDef, BlockPos, Chunk, ChunkPos, Registry, World, AIR};

fn setup(roof: bool) -> (Factory, usize) {
    let mut reg = Registry::new();
    let panel = reg
        .register(BlockDef::solid("base:solar_panel_t1", 1))
        .unwrap();
    let wire = reg.register(BlockDef::solid("base:cable", 2)).unwrap();
    let bank = reg.register(BlockDef::solid("base:battery", 3)).unwrap();
    let stone = reg.register(BlockDef::solid("base:stone", 4)).unwrap();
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
    world.set_block(at(1), wire);
    world.set_block(at(2), bank);
    if roof {
        world.set_block(BlockPos::new(0, 5, 1), stone);
    }
    let events = world.drain_events();
    f.on_events(&world, &events);
    let store = f.power.store_at(at(2)).unwrap();
    (f, store)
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
