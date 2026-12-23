#![allow(dead_code)]
//! Shared rig for the busbar tests.

use mw_machine::{BusBlock, CableKind, Factory, GeneratorKind, Plant};
use mw_power::{FlowAllocator, Grid, GridSpec, LoadReq, Port, Power, PowerClient};
use mw_world::{coord, BlockId, BlockPos, Chunk, World};
use std::sync::{Arc, Mutex};

pub const CABLE: BlockId = BlockId(1);
pub const GEN: BlockId = BlockId(2);
pub const BUS: BlockId = BlockId(3);
pub const RELAY: BlockId = BlockId(4);
pub const TERM_T3: BlockId = BlockId(5);
pub const TERM_T1: BlockId = BlockId(6);
pub const REMOTE: BlockId = BlockId(7);

pub fn at(x: i32) -> BlockPos {
    BlockPos::new(coord(x), 15, 0)
}

/// Whole-batch loads on one node. `granted` shows what each batch received.
pub struct Loads {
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

pub struct Site {
    pub world: World,
    pub factory: Factory,
}

impl Site {
    pub fn new(gen_tier: u8, gen_output: Power) -> Self {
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

    pub fn put(&mut self, pos: BlockPos, block: BlockId) {
        if !self.world.is_loaded(pos.chunk()) {
            self.world.insert_chunk(pos.chunk(), Chunk::default());
        }
        self.world.set_block(pos, block);
        let events = self.world.drain_events();
        self.factory.on_events(&self.world, &events);
    }

    pub fn run(&mut self, to: u64) {
        self.factory.tick_to(to).unwrap();
    }

    pub fn load(&mut self, at: BlockPos, demand: &[Power]) -> Arc<Mutex<Vec<Power>>> {
        let granted = Arc::new(Mutex::new(Vec::new()));
        let node = self.factory.cable_node(at).expect("cable node");
        self.factory.plant.add_client(Box::new(Loads {
            node,
            demand: demand.to_vec(),
            granted: granted.clone(),
        }));
        granted
    }

    pub fn supply(&mut self, pos: BlockPos, output: Power) {
        let i = self.factory.power.source_at(pos).expect("generator");
        self.factory.plant.grid_mut().set_free_output(i, output);
    }
}
