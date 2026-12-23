//! Mixed-factory parallel equivalence test (#1080): item links, fluid links,
//! thermal-style window loads, and gated wells run with zero fallbacks and match
//! `tick_to` step by step.
mod common;
use common::*;
use mw_logistics::belt::{Line, Segment};
use mw_logistics::client::{FluidLink, ItemLink};
use mw_logistics::fluid::{FluidLine, FluidSegment};
use mw_logistics::links::{LinkSet, SharedLinks};
use mw_logistics::store::{Chest, Tank};
use mw_machine::*;
use mw_power::*;
use mw_world::BlockPos;
use std::sync::{Arc, RwLock};

fn flow_plant(avail: Power) -> Plant {
    let spec = GridSpec {
        nodes: 1,
        sources: vec![source(avail)],
        ..Default::default()
    };
    let mut grid = Grid::new(spec);
    grid.set_free_output(0, avail);
    Plant::new(grid, Box::new(FlowAllocator))
}

struct WindowLoad {
    port: Port,
    demand: Power,
    period_ms: u64,
    granted_sum: u64,
}

impl PowerClient for WindowLoad {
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

struct SharedLoad(Arc<RwLock<WindowLoad>>);

impl PowerClient for SharedLoad {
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

struct FixedGate(u32);

impl SourceGate for FixedGate {
    fn draw(&mut self, _: BlockPos, _: FluidId, wanted: u32) -> u32 {
        let take = self.0.min(wanted);
        self.0 -= take;
        take
    }
}

struct Rig {
    factory: Factory,
    furnace: Arc<RwLock<WindowLoad>>,
    chest: Arc<RwLock<Chest>>,
    tank: Arc<RwLock<Tank>>,
}

fn build_mixed(machines: usize) -> Rig {
    let mut f = Factory::new(flow_plant(10_000));
    for i in 0..machines {
        let mut m = machine(3, 1, i as u32, 200);
        m.input.insert(ORE, 400);
        m.set_order(stamp(), 40, 0).unwrap();
        f.plant.add_machine(m);
    }
    let well_id = f.plant.add_machine({
        let mut m = machine(3, 1, machines as u32, 0).with_tanks(&[], &[10_000]);
        let well_recipe = Recipe {
            id: 99,
            min_tier: 0,
            inputs: vec![],
            outputs: vec![],
            fluids: FluidIo {
                outputs: vec![(1, 500)],
                source: true,
                ..Default::default()
            },
            modes: vec![Mode {
                duration_ms: 1_000,
                power: 10,
            }],
        };
        m.set_gate(
            Arc::new(RwLock::new(FixedGate(20_000))),
            BlockPos::new(5, 0, 0),
        );
        m.set_order(well_recipe, 20, 0).unwrap();
        m
    });
    let out_chest = Arc::new(RwLock::new(Chest::new(1, 500)));
    let out_tank = Arc::new(RwLock::new(Tank::new(10_000)));
    let links = Arc::new(RwLock::new(LinkSet::new(
        vec![ItemLink {
            line: Line::new(vec![Segment::FAST]),
            pump: None,
            motor: None,
            src: f.machine_face(0, vec![PLATE]).unwrap(),
            dst: out_chest.clone(),
        }],
        vec![FluidLink {
            line: FluidLine::new(vec![FluidSegment::tier(1)]),
            src: f.machine_tank(well_id, true, 0).unwrap(),
            dst: out_tank.clone(),
        }],
    )));
    f.plant.add_client(Box::new(SharedLinks(links)));
    let furnace = Arc::new(RwLock::new(WindowLoad {
        port: Port {
            node: 0,
            tier: 3,
            width: 1,
            seq: (machines + 1) as u32,
        },
        demand: 25,
        period_ms: 500,
        granted_sum: 0,
    }));
    f.plant.add_client(Box::new(SharedLoad(furnace.clone())));
    assert!(!f.plant.is_exposed());
    Rig {
        factory: f,
        furnace,
        chest: out_chest,
        tank: out_tank,
    }
}

#[test]
fn mixed_factory_parallel_matches_serial_with_zero_fallbacks() {
    let mut serial = build_mixed(16);
    let mut parallel = build_mixed(16);
    for t in [50, 100, 500, 1_000, 2_350, 10_000, 12_500] {
        serial.factory.tick_to(t).unwrap();
        let stats = parallel
            .factory
            .tick_to_parallel(t, &ReversePages, 5)
            .unwrap();
        assert_eq!(stats.fallback_solves, 0, "t={t}");
        for id in 0..=16 {
            assert_eq!(
                *serial.factory.plant.machine(id),
                *parallel.factory.plant.machine(id),
                "id={id} t={t}"
            );
        }
        assert_eq!(
            serial.chest.read().unwrap().count_of(PLATE),
            parallel.chest.read().unwrap().count_of(PLATE)
        );
        assert_eq!(
            serial.tank.read().unwrap().amount(),
            parallel.tank.read().unwrap().amount()
        );
        assert_eq!(
            serial.furnace.read().unwrap().granted_sum,
            parallel.furnace.read().unwrap().granted_sum
        );
    }
}
