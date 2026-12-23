//! Scene builder for the `parallel_mixed` benchmark example (#1080).
use mw_logistics::belt::{Line, Segment};
use mw_logistics::client::{FluidLink, ItemLink};
use mw_logistics::fluid::{FluidLine, FluidSegment};
use mw_logistics::links::{LinkSet, SharedLinks};
use mw_logistics::store::{Chest, Tank};
use mw_machine::{
    Factory, FluidIo, Gate, Inventory, Machine, MachineView, Mode, Plant, Recipe, SourceGate,
};
use mw_power::{
    FlowAllocator, Grid, GridSpec, LoadReq, Port, Power, PowerClient, Source, SourceKind,
};
use mw_world::BlockPos;
use std::sync::{Arc, RwLock};

pub const ORE: u32 = 1;
pub const PLATE: u32 = 2;
pub const WATER: u32 = 1;

struct FixedGate(u64);
impl SourceGate for FixedGate {
    fn draw(&mut self, _: BlockPos, _: u32, wanted: u32) -> u32 {
        let take = self.0.min(u64::from(wanted)) as u32;
        self.0 -= u64::from(take);
        take
    }
}

pub struct ThermalLoad {
    port: Port,
    demand: Power,
    period_ms: u64,
    pub granted_sum: u64,
}

impl PowerClient for ThermalLoad {
    fn requests(&self, _: u64) -> Vec<LoadReq> {
        vec![LoadReq {
            id: 0,
            port: self.port,
            min_tier: 0,
            demand: self.demand,
        }]
    }
    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        Some((now_ms / self.period_ms + 1) * self.period_ms)
    }
    fn step(&mut self, _: u64, granted: &[Power]) {
        self.granted_sum += granted.first().copied().unwrap_or(0);
    }
    fn supports_parallel_window(&self) -> bool {
        true
    }
}

struct SharedThermal(Arc<RwLock<ThermalLoad>>);
impl PowerClient for SharedThermal {
    fn requests(&self, now_ms: u64) -> Vec<LoadReq> {
        self.0.read().unwrap().requests(now_ms)
    }
    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        self.0.read().unwrap().next_event_ms(now_ms)
    }
    fn step(&mut self, now_ms: u64, granted: &[Power]) {
        self.0.write().unwrap().step(now_ms, granted);
    }
    fn supports_parallel_window(&self) -> bool {
        true
    }
}

pub struct Scene {
    pub factory: Factory,
    pub machines: usize,
    pub thermal: Arc<RwLock<ThermalLoad>>,
    pub out_chest: Arc<RwLock<Chest>>,
    pub out_tank: Arc<RwLock<Tank>>,
}

fn stamp_recipe() -> Recipe {
    Recipe {
        id: 1,
        min_tier: 0,
        inputs: vec![(ORE, 1)],
        outputs: vec![(PLATE, 1)],
        fluids: FluidIo::default(),
        modes: vec![Mode {
            duration_ms: 1_000,
            power: 20,
        }],
    }
}

fn well_recipe() -> Recipe {
    Recipe {
        id: 2,
        min_tier: 0,
        inputs: vec![],
        outputs: vec![],
        fluids: FluidIo {
            outputs: vec![(WATER, 500)],
            source: true,
            ..Default::default()
        },
        modes: vec![Mode {
            duration_ms: 1_000,
            power: 10,
        }],
    }
}

pub fn build_scene(n: usize) -> Scene {
    let supply = (n as u64) * 30 + 10_000;
    let port0 = Port {
        node: 0,
        tier: 3,
        width: 1,
        seq: 0,
    };
    let spec = GridSpec {
        nodes: 1,
        links: vec![],
        sources: vec![Source {
            port: port0,
            kind: SourceKind::Free,
            priority: 1,
            max_output: supply,
        }],
        stores: vec![],
    };
    let mut grid = Grid::new(spec);
    grid.set_free_output(0, supply);
    let mut factory = Factory::new(Plant::new(grid, Box::new(FlowAllocator)));
    let dry = stamp_recipe();
    for i in 0..n {
        let port = Port {
            node: 0,
            tier: 3,
            width: 1,
            seq: i as u32 + 1,
        };
        let mut m = Machine::new(3, 1, port, Inventory::new(200), Inventory::new(200));
        m.input.insert(ORE, 100);
        m.set_order(dry.clone(), 100, 0).unwrap();
        factory.plant.add_machine(m);
    }
    let well_id = factory.plant.add_machine({
        let port = Port {
            node: 0,
            tier: 3,
            width: 1,
            seq: n as u32 + 1,
        };
        let mut m = Machine::new(3, 1, port, Inventory::new(0), Inventory::new(0))
            .with_tanks(&[], &[100_000]);
        let gate: Gate = Arc::new(RwLock::new(FixedGate(1_000_000)));
        m.set_gate(gate, BlockPos::new(5, 0, 0));
        m.set_order(well_recipe(), 1_000, 0).unwrap();
        m
    });
    let out_chest = Arc::new(RwLock::new(Chest::new(1, 10_000)));
    let out_tank = Arc::new(RwLock::new(Tank::new(100_000)));
    let links = Arc::new(RwLock::new(LinkSet::new(
        vec![ItemLink {
            line: Line::new(vec![Segment::FAST]),
            pump: None,
            motor: None,
            src: factory.machine_face(0, vec![PLATE]).unwrap(),
            dst: out_chest.clone(),
        }],
        vec![FluidLink {
            line: FluidLine::new(vec![FluidSegment::tier(1)]),
            src: factory.machine_tank(well_id, true, 0).unwrap(),
            dst: out_tank.clone(),
        }],
    )));
    factory.plant.add_client(Box::new(SharedLinks(links)));
    let thermal = Arc::new(RwLock::new(ThermalLoad {
        port: Port {
            node: 0,
            tier: 3,
            width: 1,
            seq: (n + 2) as u32,
        },
        demand: 25,
        period_ms: 500,
        granted_sum: 0,
    }));
    factory
        .plant
        .add_client(Box::new(SharedThermal(thermal.clone())));
    assert!(!factory.plant.is_exposed());
    Scene {
        factory,
        machines: n + 1,
        thermal,
        out_chest,
        out_tank,
    }
}

pub fn digest(s: &Scene) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mix = |h: &mut u64, v: u64| {
        for b in v.to_le_bytes() {
            *h = (*h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
        }
    };
    for id in 0..s.machines {
        let m = s.factory.plant.machine(id);
        mix(&mut h, m.energy_used());
        mix(&mut h, u64::from(m.output.count(PLATE)));
        mix(&mut h, u64::from(m.input.count(ORE)));
    }
    mix(&mut h, s.thermal.read().unwrap().granted_sum);
    mix(
        &mut h,
        u64::from(s.out_chest.read().unwrap().count_of(PLATE)),
    );
    mix(&mut h, u64::from(s.out_tank.read().unwrap().amount()));
    h
}
