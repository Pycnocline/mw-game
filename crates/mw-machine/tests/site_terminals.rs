//! Site terminals: grid sources and stores a host module owns at positions of its own blocks.
//! They follow every network build, keep their fuel while their spec is unchanged, and hand
//! back what they held when retired.

use mw_machine::{CableKind, Factory, Plant, SiteKind, SiteSpec};
use mw_power::{ChargeMode, FlowAllocator, Grid, GridSpec, SourceKind};
use mw_world::{coord, BlockId, BlockPos, Chunk, Face, World, AIR};

const WIRE: BlockId = BlockId(1);

fn at(x: i32, z: i32) -> BlockPos {
    BlockPos::new(coord(x), 15, coord(z))
}

fn source(tier: u8, max_output: u64) -> SiteSpec {
    SiteSpec {
        tier,
        width: 1,
        priority: 3,
        kind: SiteKind::Source {
            kind: SourceKind::Fuel,
            max_output,
        },
    }
}

struct Site {
    world: World,
    factory: Factory,
    ring: Vec<BlockPos>,
}

impl Site {
    fn new() -> Self {
        let mut world = World::new();
        let mut factory = Factory::new(Plant::new(
            Grid::new(GridSpec::default()),
            Box::new(FlowAllocator),
        ));
        factory.cables.register(
            WIRE,
            CableKind {
                rated_tier: 3,
                capacity: 900,
            },
        );
        let mut ring = Vec::new();
        for x in -3i32..=3 {
            for z in -2i32..=2 {
                if x.abs() == 3 || z.abs() == 2 {
                    ring.push(at(x, z));
                }
                for p in [at(x, z), at(x, z).neighbor(Face::PosY)] {
                    if !world.is_loaded(p.chunk()) {
                        world.insert_chunk(p.chunk(), Chunk::default());
                    }
                }
            }
        }
        world.drain_events();
        for &p in &ring {
            world.set_block(p, WIRE);
        }
        let events = world.drain_events();
        factory.on_events(&world, &events);
        Self {
            world,
            factory,
            ring,
        }
    }

    fn edit(&mut self, pos: BlockPos, block: BlockId) {
        self.world.set_block(pos, block);
        let events = self.world.drain_events();
        self.factory.on_events(&self.world, &events);
    }

    fn node_of_source(&self, pos: BlockPos) -> usize {
        let i = self.factory.power.site_source(pos).expect("source here");
        self.factory.plant.grid().spec().sources[i].port.node
    }
}

#[test]
fn a_site_source_attaches_to_the_adjacent_cable_and_follows_rebuilds() {
    let mut site = Site::new();
    let port = at(0, 2).neighbor(Face::PosY);
    let retired = site.factory.set_site_terminals(&[(port, source(3, 270))]);
    assert!(retired.is_empty());
    let cable = site.ring.iter().position(|&p| p == at(0, 2));
    assert_eq!(Some(site.node_of_source(port)), cable);
    // The host feeds it; the grid can then offer the output.
    let i = site.factory.power.site_source(port).unwrap();
    site.factory.plant.grid_mut().add_fuel(i, 5_000);
    // An unrelated rebuild (a cable far away breaks) must not strand the source.
    site.edit(at(-1, -2), AIR);
    assert!(site.node_of_source(port) < site.factory.plant.grid().spec().nodes);
    // Equal spec: same terminal, same fuel.
    assert!(site
        .factory
        .set_site_terminals(&[(port, source(3, 270))])
        .is_empty());
    assert_eq!(site.factory.power.site_source(port), Some(i));
    assert_eq!(site.factory.plant.grid().fuel(i), 5_000);
}

#[test]
fn a_changed_or_removed_site_terminal_returns_its_energy() {
    let mut site = Site::new();
    let port = at(0, 2).neighbor(Face::PosY);
    site.factory.set_site_terminals(&[(port, source(3, 270))]);
    let i = site.factory.power.site_source(port).unwrap();
    site.factory.plant.grid_mut().add_fuel(i, 700);
    // A different spec replaces the terminal.
    let retired = site.factory.set_site_terminals(&[(port, source(3, 810))]);
    assert_eq!(retired, vec![(port, 700)]);
    let j = site.factory.power.site_source(port).unwrap();
    assert_ne!(i, j);
    assert_eq!(site.factory.plant.grid().fuel(j), 0);
    let retired = site.factory.set_site_terminals(&[]);
    assert_eq!(retired, vec![(port, 0)]);
    assert_eq!(site.factory.power.site_source(port), None);
}

#[test]
fn a_site_store_is_a_store_and_not_a_source() {
    let mut site = Site::new();
    let port = at(0, -2).neighbor(Face::PosY);
    let spec = SiteSpec {
        tier: 2,
        width: 1,
        priority: 5,
        kind: SiteKind::Store {
            capacity: 9_000,
            leak: 0,
            charge: ChargeMode::Any,
        },
    };
    site.factory.set_site_terminals(&[(port, spec)]);
    assert_eq!(site.factory.power.site_source(port), None);
    let s = site.factory.power.site_store(port).unwrap();
    site.factory.plant.grid_mut().set_stored(s, 4_000);
    assert_eq!(site.factory.plant.grid().stored(s), 4_000);
    // Site terminals are the host's to save: the block-power save does not list them.
    assert!(site
        .factory
        .power
        .energy_levels(site.factory.plant.grid())
        .is_empty());
}

#[test]
fn modules_with_different_owners_never_retire_each_other() {
    let mut site = Site::new();
    let a = at(0, 2).neighbor(Face::PosY);
    let b = at(0, -2).neighbor(Face::PosY);
    site.factory
        .set_site_terminals_for("plants", &[(a, source(3, 270))]);
    let i = site.factory.power.site_source(a).unwrap();
    site.factory.plant.grid_mut().add_fuel(i, 900);
    // Another module sets its own set: the first module's terminal stays, with its fuel.
    site.factory
        .set_site_terminals_for("storage", &[(b, source(3, 90))]);
    assert_eq!(site.factory.power.site_source(a), Some(i));
    assert_eq!(site.factory.plant.grid().fuel(i), 900);
    assert!(site.factory.power.site_source(b).is_some());
    // Emptying one module's set retires only its terminals.
    let retired = site.factory.set_site_terminals_for("plants", &[]);
    assert_eq!(retired, vec![(a, 900)]);
    assert!(site.factory.power.site_source(b).is_some());
    // A position another owner holds is left alone by a want on it.
    site.factory
        .set_site_terminals_for("plants", &[(b, source(3, 270))]);
    assert!(site.factory.power.site_source(b).is_some());
    assert_eq!(site.factory.power.site_source(a), None);
}
