//! One world tick: a press and a pump-like client share a grid, and the result does
//! not depend on how the caller slices time.

use mw_machine::*;
use mw_power::*;
use mw_world::{BlockDef, BlockId, BlockPos, Chunk, ChunkPos, Registry, World, AIR};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

const ORE: u32 = 1;
const PLATE: u32 = 2;
const PULSE: u64 = 1000;

/// Wants 2 units/s and pulses once per second if that power arrived.
struct Pulser {
    port: Port,
    next: u64,
    pulses: Arc<AtomicU32>,
    last: u64,
}

impl PowerClient for Pulser {
    fn requests(&self, _now: u64) -> Vec<LoadReq> {
        vec![LoadReq {
            id: 0,
            port: self.port,
            min_tier: 0,
            demand: 2,
        }]
    }

    fn next_event_ms(&self, _now: u64) -> Option<u64> {
        Some(self.next)
    }

    fn step(&mut self, now: u64, granted: &[Power]) {
        while self.next <= now {
            if granted[0] == 2 {
                self.pulses.fetch_add(1, Ordering::Relaxed);
            }
            self.last = self.next;
            self.next += PULSE;
        }
    }
}

fn build(output: Power) -> (Factory, World, BlockId, BlockId, Arc<AtomicU32>) {
    let mut reg = Registry::new();
    let wire = reg.register(BlockDef::solid("base:wire", 1)).unwrap();
    let press = reg.register(BlockDef::solid("base:press", 2)).unwrap();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let mut spec = GridSpec {
        nodes: 0,
        ..Default::default()
    };
    let port = Port {
        node: 0,
        tier: 1,
        width: 1,
        seq: 0,
    };
    spec.sources.push(Source {
        port,
        kind: SourceKind::Free,
        priority: 1,
        max_output: 30,
    });
    let mut grid = Grid::new(spec);
    grid.set_free_output(0, output);
    let mut f = Factory::new(Plant::new(grid, Box::new(GreedyAllocator)));
    f.cables.register(
        wire,
        CableKind {
            rated_tier: 1,
            capacity: 60,
        },
    );
    let kind = MachineKind {
        tier: 1,
        slots: 1,
        width: 1,
        input_cap: 100,
        output_cap: 100,
        tanks_in: vec![],
        tanks_out: vec![],
    };
    f.machines.register(press, kind);
    let pulses = Arc::new(AtomicU32::new(0));
    let pump_port = Port {
        node: 0,
        tier: 1,
        width: 1,
        seq: 50,
    };
    let pulser = Pulser {
        port: pump_port,
        next: PULSE,
        pulses: pulses.clone(),
        last: 0,
    };
    f.plant.add_client(Box::new(pulser));
    (f, world, wire, press, pulses)
}

fn run(output: Power, steps: &[u64]) -> (u32, u32, Energy) {
    let (mut f, mut world, wire, press, pulses) = build(output);
    world.set_block(BlockPos::new(0, 0, 0), wire);
    world.set_block(BlockPos::new(1, 0, 0), press);
    let events = world.drain_events();
    f.on_events(&world, &events);
    let id = f.machines.machine_at(BlockPos::new(1, 0, 0)).unwrap();
    f.plant.grid_mut().set_source_node(0, 0);
    let recipe = Recipe {
        id: 1,
        min_tier: 0,
        inputs: vec![(ORE, 1)],
        outputs: vec![(PLATE, 1)],
        fluids: Default::default(),
        modes: vec![Mode {
            duration_ms: 2000,
            power: 20,
        }],
    };
    f.plant.machine_mut(id).insert(ORE, 3);
    f.plant.machine_mut(id).set_order(recipe, 3, 0).unwrap();
    for &t in steps {
        f.tick_to(t).unwrap();
    }
    let m = f.plant.machine(id);
    (
        pulses.load(Ordering::Relaxed),
        m.output.count(PLATE),
        m.energy_used(),
    )
}

#[test]
fn same_result_however_time_is_sliced() {
    // 22 units/s: the press (20) and the pulser (2) both fit. Six seconds.
    let whole = run(22, &[6000]);
    assert_eq!(whole, (6, 3, 120_000));
    assert_eq!(run(22, &[1, 999, 1000, 1500, 2499, 2500, 6000]), whole);
    let fine: Vec<u64> = (1..=60).map(|i| i * 100).collect();
    assert_eq!(run(22, &fine), whole);
}

#[test]
fn clients_before_new_batches_when_power_is_short() {
    // 21 units/s: the pulser (2) is served before a new press batch (20), so the
    // press never starts a batch and the pulser keeps pulsing.
    let (pulses, plates, used) = run(21, &[6000]);
    assert_eq!((pulses, plates, used), (6, 0, 0));
}
