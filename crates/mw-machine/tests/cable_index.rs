//! Real block edits across X/Y/Z chunk seams, compared with cold rewiring.

mod common;

use common::{stamp, ORE};
use mw_machine::{CableKind, Factory, FreeModel, GeneratorKind, MachineKind, Plant};
use mw_power::{FlowAllocator, Grid, GridSpec, PageExecutor};
use mw_world::{coord, BlockId, BlockPos, Chunk, Face, World, AIR};

const WIRE: BlockId = BlockId(1);
const PRESS: BlockId = BlockId(2);
const GENERATOR: BlockId = BlockId(3);

fn wire() -> CableKind {
    CableKind {
        rated_tier: 3,
        capacity: 900,
    }
}

fn generator() -> GeneratorKind {
    GeneratorKind {
        tier: 3,
        width: 1,
        max_output: 40,
        priority: 1,
        fuel: None,
        free: None,
    }
}

fn at(x: i32, z: i32) -> BlockPos {
    BlockPos::new(coord(x), 15, coord(z))
}

struct Pages;

impl PageExecutor for Pages {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Send + Sync>(
        &self,
        data: &mut [T],
        size: usize,
        visit: F,
    ) {
        for (i, page) in data.chunks_mut(size).enumerate().rev() {
            visit(i * size, page);
        }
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
        factory.cables.register(WIRE, wire());
        factory.power.register_generator(GENERATOR, generator());
        factory.machines.register(
            PRESS,
            MachineKind {
                tier: 3,
                slots: 1,
                width: 1,
                input_cap: 10_000,
                output_cap: 10_000,
                tanks_in: vec![],
                tanks_out: vec![],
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
        for x in [-2, 2] {
            world.set_block(at(x, -2).neighbor(Face::NegY), GENERATOR);
        }
        for p in [at(-3, 0), at(-1, 2), at(1, -2), at(3, 0)] {
            world.set_block(p.neighbor(Face::PosY), PRESS);
        }
        let events = world.drain_events();
        factory.on_events(&world, &events);
        for i in 0..2 {
            factory.plant.grid_mut().set_free_output(i, 40);
        }
        for i in 0..4 {
            let mut m = factory.plant.machine_mut(i);
            m.input.insert(ORE, 10_000);
            let mut recipe = stamp();
            recipe.modes[0].duration_ms = 73;
            m.set_order(recipe, 50, 0).unwrap();
        }
        let stats = factory.plant.advance_parallel(1, &Pages, 3).unwrap();
        assert_eq!(stats.mesh_solves, 1);
        assert_eq!(factory.plant.flows().source_out, [40, 40]);
        Self {
            world,
            factory,
            ring,
        }
    }

    fn apply(&mut self) {
        let events = self.world.drain_events();
        assert!(self.factory.on_events(&self.world, &events).is_empty());
    }

    fn edit(&mut self, pos: BlockPos, block: BlockId) {
        self.world.set_block(pos, block);
        self.apply();
    }
}

#[test]
fn breaks_and_repairs_keep_other_slots_and_match_full_rewiring() {
    let (mut site, mut reference) = (Site::new(), Site::new());
    // Include node zero, whose removal changes the component representative.
    let mut now = 1;
    for p in [at(-3, -2), at(-1, -2), at(0, -2), at(-3, -1), at(0, 2)] {
        for block in [AIR, WIRE] {
            reference.factory.rebuild_cables();
            reference.edit(p, block);
            site.edit(p, block);
            let f = &site.factory;
            for (i, &q) in site.ring.iter().enumerate() {
                let present = q != p || block == WIRE;
                assert_eq!(f.cable_node(q), present.then_some(i));
            }
            let spec = f.plant.grid().spec();
            assert_eq!(spec.nodes, site.ring.len());
            assert_eq!(spec.links.len(), spec.nodes - 2 * usize::from(block == AIR));
            now += 51;
            reference.factory.tick_to(now).unwrap();
            let stats = site.factory.plant.advance_parallel(now, &Pages, 3).unwrap();
            assert_eq!(stats.mesh_solves + stats.fallback_solves, 0);
            let (a, b) = (&site.factory.plant, &reference.factory.plant);
            assert_eq!(a.flows(), b.flows());
            for i in 0..4 {
                assert_eq!(a.machine_state(i), b.machine_state(i));
            }
        }
    }
}

#[test]
fn adjacent_terminal_second_cut_or_replacement_invalidates_local_slots() {
    for p in [at(-3, 0), at(2, -2)] {
        let mut site = Site::new();
        site.edit(p, AIR);
        assert_eq!(site.factory.plant.grid().spec().nodes, site.ring.len());
        // The detached terminal has a dedicated node, not the old cable slot.
        assert_eq!(site.factory.cable_node(at(3, 2)), Some(site.ring.len() - 2));
    }
    let mut site = Site::new();
    site.edit(at(0, -2), AIR);
    site.edit(at(0, 2), AIR);
    assert_eq!(site.factory.plant.grid().spec().nodes, site.ring.len() - 2);
    site.factory.tick_to(99).unwrap();

    let mut site = Site::new();
    site.edit(at(0, -2), AIR);
    let weak = BlockId(4);
    site.factory.cables.register(
        weak,
        CableKind {
            capacity: 1,
            ..wire()
        },
    );
    site.edit(at(0, -2), weak);
    let spec = site.factory.plant.grid().spec();
    assert_eq!(spec.links.iter().filter(|l| l.capacity == 1).count(), 2);
}

#[test]
fn external_changes_and_pending_loads_force_a_rebuild() {
    let p = at(0, -2);
    for change in 0..6 {
        let mut site = Site::new();
        let f = &mut site.factory;
        match change {
            0 => f.cables.register(WIRE, wire()),
            1 => {
                let state = f.plant.machine_state(0);
                f.machines.park(p, state);
                f.power.park(p, 1);
            }
            2 => {
                let spec = f.plant.grid().spec().clone();
                f.plant.grid_mut().set_network(spec.nodes, spec.links);
                assert_eq!(f.cable_node(p), None);
            }
            3 => {
                f.cables.apply(&site.world, &[]);
            }
            4 => f.power = Site::new().factory.power,
            _ => f.machines = Site::new().factory.machines,
        }
        site.edit(p, AIR);
        assert_eq!(site.factory.plant.grid().spec().nodes, site.ring.len() - 1);
        assert_eq!(site.factory.power.parked().count(), 0);
        assert_eq!(site.factory.machines.parked().count(), 0);
    }
}

#[test]
fn unloading_and_reloading_unchanged_terrain_preserves_the_gap_and_slot_map() {
    let mut site = Site::new();
    site.edit(at(0, -2), AIR);
    let c = at(-1, -1).chunk();
    let node = site.factory.cable_node(at(-1, -2)).unwrap();
    let chunk = site.world.remove_chunk(c).unwrap();
    site.apply();
    assert_eq!(site.factory.cable_node(at(-1, -2)), Some(node));
    site.world.insert_chunk(c, chunk);
    site.apply();
    assert_eq!(site.factory.cable_node(at(-1, -2)), Some(node));
    assert_eq!(site.factory.cable_node(at(0, -2)), None);
    assert_eq!(site.factory.plant.grid().spec().nodes, site.ring.len());
}

#[test]
fn active_solar_count_tracks_re_registration_and_removal() {
    let mut site = Site::new();
    let f = &mut site.factory;
    assert!(!f.power.has_sun());
    let mut panel = generator();
    panel.free = Some(FreeModel::Sun);
    f.power.register_generator(GENERATOR, panel);
    assert!(f.power.has_sun());
    for x in [-2, 2] {
        site.edit(at(x, -2).neighbor(Face::NegY), AIR);
        assert_eq!(site.factory.power.has_sun(), x == -2);
    }
}

#[test]
fn external_terminal_moves_cannot_survive_factory_rebinding() {
    for method in 0..3 {
        let mut site = Site::new();
        let pos = at(0, -2);
        let node = site.factory.cable_node(pos).unwrap();
        let plant = &mut site.factory.plant;
        match method {
            0 => plant.set_machine_node(0, node),
            1 => plant.machine_mut(0).set_node(node),
            _ => plant
                .machine_handle(0)
                .unwrap()
                .upgrade()
                .unwrap()
                .write()
                .unwrap()
                .set_node(node),
        }
        site.edit(pos, AIR);
        assert_eq!(site.factory.plant.grid().spec().nodes, site.ring.len() - 1);
        site.factory.tick_to(8).unwrap();
        assert_eq!(site.factory.plant.flows().source_out, [40, 40]);
    }
}

#[test]
fn moving_the_gap_without_elapsed_time_publishes_only_the_final_routes() {
    let (mut site, mut cold) = (Site::new(), Site::new());
    let (a, b) = (at(-3, -2), at(0, 2));
    for edits in [vec![(a, AIR)], vec![(a, WIRE), (b, AIR)], vec![(b, WIRE)]] {
        for (pos, block) in edits {
            site.edit(pos, block);
            cold.factory.rebuild_cables();
            cold.edit(pos, block);
        }
        let fast = &mut site.factory.plant;
        let stats = fast.advance_parallel(1, &Pages, 2).unwrap();
        assert_eq!(stats.mesh_solves + stats.fallback_solves, 0);
        cold.factory.tick_to(1).unwrap();
        assert_eq!(fast.flows(), cold.factory.plant.flows());
    }
}
