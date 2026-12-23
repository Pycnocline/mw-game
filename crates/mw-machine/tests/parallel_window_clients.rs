//! Integration tests for #1080: `Plant::remove_client`, per-machine gating,
//! and non-exposing `MachineFace`/`machine_tank`.
mod common;
use common::*;
use mw_logistics::Stack;
use mw_machine::*;
use mw_power::*;
use mw_world::{BlockPos, WorldEvent};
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

struct LegacyClient;
impl PowerClient for LegacyClient {
    fn requests(&self, _: u64) -> Vec<LoadReq> {
        Vec::new()
    }
    fn next_event_ms(&self, _: u64) -> Option<u64> {
        None
    }
    fn step(&mut self, _: u64, _: &[Power]) {}
}

struct FixedGate(u32);
impl SourceGate for FixedGate {
    fn draw(&mut self, _: BlockPos, _: FluidId, wanted: u32) -> u32 {
        let take = self.0.min(wanted);
        self.0 -= take;
        take
    }
}

struct LogClient(u8, Arc<RwLock<Vec<u8>>>);
impl PowerClient for LogClient {
    fn requests(&self, _: u64) -> Vec<LoadReq> {
        Vec::new()
    }
    fn next_event_ms(&self, _: u64) -> Option<u64> {
        None
    }
    fn step(&mut self, _: u64, _: &[Power]) {
        self.1.write().unwrap().push(self.0);
    }
}

#[test]
fn remove_client_preserves_order_prevents_leaks_and_unblocks_parallel() {
    let mut p = flow_plant(200);
    let mut m = machine(3, 1, 0, 100);
    m.input.insert(ORE, 10);
    m.set_order(stamp(), 5, 0).unwrap();
    p.add_machine(m);
    let log = Arc::new(RwLock::new(Vec::new()));
    let c0 = p.add_client(Box::new(LogClient(0, log.clone())));
    let c1 = p.add_client(Box::new(LogClient(1, log.clone())));
    let c2 = p.add_client(Box::new(LogClient(2, log.clone())));
    assert_eq!(p.client_count(), 3);
    assert!(p.remove_client(c1).is_some());
    assert!(p.remove_client(c1).is_none());
    assert_eq!(p.client_count(), 2);
    let stats = p.advance_parallel(100, &ReversePages, 4).unwrap();
    assert_eq!(stats.fallback_solves, 1);
    assert_eq!(*log.read().unwrap(), vec![0, 2, 0, 2]);
    assert!(p.remove_client(c0).is_some() && p.remove_client(c2).is_some());
    assert_eq!(p.client_count(), 0);
    assert_eq!(
        p.advance_parallel(1_000, &ReversePages, 4)
            .unwrap()
            .fallback_solves,
        0
    );
}

#[test]
fn default_power_client_falls_back_to_event_driver() {
    let mut p = flow_plant(100);
    p.add_client(Box::new(LegacyClient));
    let mut m = machine(3, 1, 0, 100);
    m.input.insert(ORE, 5);
    m.set_order(stamp(), 5, 0).unwrap();
    p.add_machine(m);
    assert!(!LegacyClient.supports_parallel_window());
    assert_eq!(
        p.advance_parallel(500, &ReversePages, 4)
            .unwrap()
            .fallback_solves,
        1
    );
}

#[test]
fn source_gate_and_per_position_gate_leave_dry_machines_eligible() {
    let mut src = source(200);
    src.port.seq = 99;
    let mut grid = Grid::new(GridSpec {
        nodes: 1,
        sources: vec![src],
        ..Default::default()
    });
    grid.set_free_output(0, 200);
    let mut f = Factory::new(Plant::new(grid, Box::new(FlowAllocator)));
    let (dry_block, wet_block) = (mw_world::BlockId(1), mw_world::BlockId(2));
    f.machines.register(
        dry_block,
        MachineKind {
            tier: 3,
            slots: 1,
            width: 1,
            input_cap: 100,
            output_cap: 100,
            tanks_in: vec![],
            tanks_out: vec![],
        },
    );
    f.machines.register(
        wet_block,
        MachineKind {
            tier: 3,
            slots: 1,
            width: 1,
            input_cap: 0,
            output_cap: 0,
            tanks_in: vec![],
            tanks_out: vec![10_000],
        },
    );
    let gate: Gate = Arc::new(RwLock::new(FixedGate(5_000)));
    f.set_source_gate(gate.clone());
    let (p_dry, p_wet) = (BlockPos::new(0, 0, 0), BlockPos::new(1, 0, 0));
    f.machines.sync(
        &mut f.plant,
        |_| 0,
        &[
            WorldEvent::BlockChanged {
                pos: p_dry,
                old: mw_world::BlockId(0),
                new: dry_block,
            },
            WorldEvent::BlockChanged {
                pos: p_wet,
                old: mw_world::BlockId(0),
                new: wet_block,
            },
        ],
    );
    let dry_id = f.machines.machine_at(p_dry).unwrap();
    let wet_id = f.machines.machine_at(p_wet).unwrap();
    assert!(!f.plant.machine(dry_id).has_gate());
    assert!(f.plant.machine(wet_id).has_gate());
    assert!(f.set_gate_at(p_dry, gate) && f.plant.machine(dry_id).has_gate());
    assert!(f.clear_gate_at(p_dry) && !f.plant.machine(dry_id).has_gate());
    f.plant.remove_machine(wet_id);
    f.plant.machine_mut(dry_id).input.insert(ORE, 500);
    f.plant
        .machine_mut(dry_id)
        .set_order(stamp(), 5, 0)
        .unwrap();
    let stats = f.tick_to_parallel(2_000, &ReversePages, 4).unwrap();
    assert_eq!(stats.fallback_solves, 0);
    assert_eq!(f.plant.machine(dry_id).energy_used(), 40_000);
}

#[test]
fn machine_face_and_tank_do_not_expose_plant() {
    let mut f = Factory::new(flow_plant(100));
    let id = f
        .plant
        .add_machine(machine(3, 1, 0, 100).with_tanks(&[1_000], &[1_000]));
    let face = f.machine_face(id, vec![PLATE]).unwrap();
    let _range = f.machine_face_range(id, 8).unwrap();
    let _sided = f.sided_face(id, 8, Some(2)).unwrap();
    let _tank = f.machine_tank(id, true, 0).unwrap();
    assert!(!f.plant.is_exposed());
    assert_eq!(
        face.write().unwrap().give(Stack {
            item: ORE,
            count: 7,
        }),
        7
    );
    assert_eq!(f.plant.machine(id).input.count(ORE), 7);
    let face2 = f.machine_face(id, vec![PLATE]).unwrap();
    assert_eq!(
        face2.write().unwrap().give(Stack {
            item: ORE,
            count: 3,
        }),
        3
    );
    let removed = f.plant.remove_machine(id).unwrap();
    assert_eq!(removed.input.count(ORE), 10);
    assert_eq!(
        face.write().unwrap().give(Stack {
            item: ORE,
            count: 1,
        }),
        0
    );
}
