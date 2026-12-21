//! Busbars, terminals and remote stations on a factory: segments of any tier
//! share one bus, limits are whole-batch, paired stations carry energy across
//! distant chunks and keep running when a chunk is unloaded.

use mw_machine::{
    BusBlock, CableKind, Factory, GeneratorKind, Plant, RemoteLinksSave, MAX_SPAN, REMOTE_UPKEEP,
};
use mw_power::{FlowAllocator, Grid, GridSpec, LoadReq, Port, Power, PowerClient};
use mw_save::Persist;
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos, World, AIR};
use std::sync::{Arc, Mutex};

const CABLE: BlockId = BlockId(1);
const GEN: BlockId = BlockId(2);
const BUS: BlockId = BlockId(3);
const RELAY: BlockId = BlockId(4);
const TERM_T3: BlockId = BlockId(5);
const TERM_T1: BlockId = BlockId(6);
const REMOTE: BlockId = BlockId(7);

fn at(x: i32) -> BlockPos {
    BlockPos::new(x, 15, 0)
}

/// Whole-batch loads on one node. `granted` shows what each batch received.
struct Loads {
    node: usize,
    demand: Vec<Power>,
    granted: Arc<Mutex<Vec<Power>>>,
}

impl PowerClient for Loads {
    fn requests(&self, _: u64) -> Vec<LoadReq> {
        self.demand
            .iter()
            .map(|&demand| LoadReq {
                id: 0,
                port: Port {
                    node: self.node,
                    tier: 7,
                    width: 4,
                    seq: 0,
                },
                min_tier: 0,
                demand,
            })
            .collect()
    }
    fn next_event_ms(&self, _: u64) -> Option<u64> {
        None
    }
    fn step(&mut self, _: u64, granted: &[Power]) {
        *self.granted.lock().unwrap() = granted.to_vec();
    }
}

struct Site {
    world: World,
    factory: Factory,
}

impl Site {
    fn new(gen_tier: u8, gen_output: Power) -> Self {
        let mut factory = Factory::new(Plant::new(
            Grid::new(GridSpec::default()),
            Box::new(FlowAllocator),
        ));
        factory.cables.register(
            CABLE,
            CableKind {
                rated_tier: 7,
                capacity: 1_000_000,
            },
        );
        factory.power.register_generator(
            GEN,
            GeneratorKind {
                tier: gen_tier,
                width: 4,
                max_output: gen_output,
                priority: 1,
                fuel: None,
                free: None,
            },
        );
        let line = |capacity, relay| BusBlock::Line { capacity, relay };
        factory.register_bus_block(BUS, line(3_000, false));
        factory.register_bus_block(RELAY, line(3_000, true));
        factory.register_bus_block(TERM_T3, BusBlock::Terminal { tier: 3 });
        factory.register_bus_block(TERM_T1, BusBlock::Terminal { tier: 1 });
        factory.register_bus_block(REMOTE, BusBlock::Remote);
        Self {
            world: World::new(),
            factory,
        }
    }

    fn put(&mut self, pos: BlockPos, block: BlockId) {
        if !self.world.is_loaded(pos.chunk()) {
            self.world.insert_chunk(pos.chunk(), Chunk::default());
        }
        self.world.set_block(pos, block);
        let events = self.world.drain_events();
        self.factory.on_events(&self.world, &events);
    }

    fn run(&mut self, to: u64) {
        self.factory.tick_to(to).unwrap();
    }

    fn load(&mut self, at: BlockPos, demand: &[Power]) -> Arc<Mutex<Vec<Power>>> {
        let granted = Arc::new(Mutex::new(Vec::new()));
        let node = self.factory.cable_node(at).expect("cable node");
        self.factory.plant.add_client(Box::new(Loads {
            node,
            demand: demand.to_vec(),
            granted: granted.clone(),
        }));
        granted
    }

    fn supply(&mut self, pos: BlockPos, output: Power) {
        let i = self.factory.power.source_at(pos).expect("generator");
        self.factory.plant.grid_mut().set_free_output(i, output);
    }
}

/// gen(0) cable(1,2) terminal(3) bus(4..=8) terminal(9) cable(10,11)
fn line(site: &mut Site) {
    site.put(at(0), GEN);
    for x in [1, 2, 10, 11] {
        site.put(at(x), CABLE);
    }
    site.put(at(3), TERM_T3);
    for x in 4..=8 {
        site.put(at(x), BUS);
    }
    site.put(at(9), TERM_T1);
}

#[test]
fn bus_carries_a_high_tier_segment_into_a_low_tier_one() {
    let mut site = Site::new(3, 1_000);
    line(&mut site);
    site.supply(at(0), 1_000);
    // The tier 1 terminal takes 30 * 4 = 120. Whole batches: 100 and 20 fit,
    // the third 10 does not, and the next one stays cut off.
    let granted = site.load(at(11), &[100, 20, 10]);
    site.run(1_000);
    assert_eq!(*granted.lock().unwrap(), vec![100, 20, 0]);
    let flows = site.factory.plant.flows();
    assert_eq!(flows.source_out, vec![120]);
}

#[test]
fn bus_does_not_carry_when_a_terminal_has_no_cable_or_the_bus_is_cut() {
    let mut site = Site::new(3, 1_000);
    line(&mut site);
    site.supply(at(0), 1_000);
    let granted = site.load(at(11), &[50]);
    site.run(1_000);
    assert_eq!(*granted.lock().unwrap(), vec![50]);
    site.put(at(6), AIR);
    site.run(2_000);
    assert_eq!(*granted.lock().unwrap(), vec![0]);
    site.put(at(6), BUS);
    site.run(3_000);
    assert_eq!(*granted.lock().unwrap(), vec![50]);
}

#[test]
fn plain_bus_cannot_turn_but_a_relay_can() {
    let mut site = Site::new(3, 1_000);
    site.put(at(0), GEN);
    site.put(at(1), CABLE);
    site.put(at(2), TERM_T3);
    // The bus goes up and over: x=3, then up to y=16, then x=4.
    let up = |x: i32, y: i32| BlockPos::new(x, y, 0);
    site.put(up(3, 15), BUS);
    site.put(up(3, 16), BUS);
    site.put(up(4, 16), BUS);
    site.put(up(5, 16), TERM_T1);
    site.put(up(6, 16), CABLE);
    site.supply(at(0), 1_000);
    let granted = site.load(up(6, 16), &[40]);
    site.run(1_000);
    assert_eq!(*granted.lock().unwrap(), vec![0], "a plain block turned");
    site.put(up(3, 16), RELAY);
    site.run(2_000);
    assert_eq!(*granted.lock().unwrap(), vec![40]);
}

#[test]
fn a_plain_stretch_longer_than_the_span_is_cut_and_a_relay_restores_it() {
    let mut site = Site::new(3, 1_000);
    site.put(at(0), GEN);
    site.put(at(1), CABLE);
    site.put(at(2), TERM_T3);
    let last = 3 + MAX_SPAN as i32; // one block too many
    for x in 3..=last {
        site.put(at(x), BUS);
    }
    site.put(at(last + 1), TERM_T1);
    site.put(at(last + 2), CABLE);
    site.supply(at(0), 1_000);
    let granted = site.load(at(last + 2), &[40]);
    site.run(1_000);
    assert_eq!(*granted.lock().unwrap(), vec![0]);
    site.put(at(3 + 32), RELAY);
    site.run(2_000);
    assert_eq!(*granted.lock().unwrap(), vec![40]);
}

/// Two bases a thousand blocks apart, joined by a pair of stations.
fn remote(site: &mut Site) -> (BlockPos, BlockPos) {
    site.put(at(0), GEN);
    site.put(at(1), CABLE);
    let (a, b) = (at(2), at(1_002));
    site.put(a, REMOTE);
    site.put(at(1_000), CABLE);
    site.put(at(1_001), CABLE);
    site.put(b, REMOTE);
    (a, b)
}

#[test]
fn remote_pair_carries_power_and_charges_upkeep_at_both_ends() {
    let mut site = Site::new(3, 2_000);
    let (a, b) = remote(&mut site);
    site.supply(at(0), 2_000);
    let granted = site.load(at(1_000), &[500]);
    site.run(1_000);
    assert_eq!(*granted.lock().unwrap(), vec![0], "not paired yet");
    site.factory.pair_remote(a, b).unwrap();
    site.run(2_000);
    assert_eq!(*granted.lock().unwrap(), vec![500]);
    // The source gives the load, plus upkeep for its own end and the far end.
    let out = site.factory.plant.flows().source_out[0];
    assert_eq!(out, 500 + 2 * REMOTE_UPKEEP);
}

#[test]
fn remote_capacity_limits_a_whole_batch() {
    let mut site = Site::new(7, 100_000);
    let (a, b) = remote(&mut site);
    site.factory.pair_remote(a, b).unwrap();
    site.supply(at(0), 100_000);
    // The upkeep at the far end rides the same link, so 9,800 still fits.
    let granted = site.load(at(1_000), &[9_800, 400]);
    site.run(1_000);
    assert_eq!(*granted.lock().unwrap(), vec![9_800, 0]);
}

#[test]
fn remote_pair_keeps_working_while_a_chunk_is_unloaded_and_survives_a_save() {
    let mut site = Site::new(3, 2_000);
    let (a, b) = remote(&mut site);
    site.factory.pair_remote(a, b).unwrap();
    site.supply(at(0), 2_000);
    let granted = site.load(at(1_000), &[300]);
    site.run(1_000);
    assert_eq!(*granted.lock().unwrap(), vec![300]);
    // The far chunk leaves view: the base keeps running, same grant.
    let far: ChunkPos = b.chunk();
    site.world.remove_chunk(far);
    let events = site.world.drain_events();
    site.factory.on_events(&site.world, &events);
    site.run(5_000);
    assert_eq!(*granted.lock().unwrap(), vec![300]);

    let bytes = RemoteLinksSave {
        factory: &mut site.factory,
    }
    .save_state();
    let mut fresh = Site::new(3, 2_000);
    let (a2, b2) = remote(&mut fresh);
    assert_eq!((a, b), (a2, b2));
    RemoteLinksSave {
        factory: &mut fresh.factory,
    }
    .load_state(&bytes)
    .unwrap();
    assert_eq!(fresh.factory.cables.remote_pairs(), vec![(a, b)]);
    fresh.supply(at(0), 2_000);
    let granted = fresh.load(at(1_000), &[300]);
    fresh.run(1_000);
    assert_eq!(*granted.lock().unwrap(), vec![300]);
    // Breaking a station ends the pair.
    fresh.put(b, AIR);
    assert!(fresh.factory.cables.remote_pairs().is_empty());
}
