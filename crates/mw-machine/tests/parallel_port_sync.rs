//! Regression tests for PR #2897 review blockers:
//! 1. Stale `PortHandle` mirror after `machine_mut` without manual `sync_ports()`.
//! 2. `flush_port` inside `Plant::machine(&self)` invalidating `window`/`dense`/`resident`.
mod common;
use common::*;
use mw_logistics::belt::{Line, Segment};
use mw_logistics::client::ItemLink;
use mw_logistics::links::{LinkSet, SharedLinks};
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::Stack;
use mw_machine::*;
use mw_power::*;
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

type Rig = (
    Factory,
    Arc<RwLock<Chest>>,
    Arc<RwLock<Chest>>,
    Arc<RwLock<LinkSet>>,
);

fn pipe_rig(side: Option<usize>) -> Rig {
    let mut f = Factory::new(flow_plant(200));
    let mut m = machine(3, 1, 0, 100);
    m.input = Inventory::new(100);
    m.output = Inventory::new(100);
    m.set_order(stamp(), 10, 0).unwrap();
    let id = f.plant.add_machine(m);
    let src_chest = Arc::new(RwLock::new(Chest::new(1, 200)));
    let dst_chest = Arc::new(RwLock::new(Chest::new(1, 200)));
    let face = f.sided_face(id, 8, side).unwrap();
    let links = Arc::new(RwLock::new(LinkSet::new(
        vec![
            ItemLink {
                line: Line::new(vec![Segment::FAST]),
                pump: None,
                motor: None,
                src: src_chest.clone(),
                dst: face.clone(),
            },
            ItemLink {
                line: Line::new(vec![Segment::FAST]),
                pump: None,
                motor: None,
                src: face,
                dst: dst_chest.clone(),
            },
        ],
        vec![],
    )));
    f.plant.add_client(Box::new(SharedLinks(links.clone())));
    (f, src_chest, dst_chest, links)
}

#[test]
fn machine_mut_output_drain_does_not_duplicate_on_tick() {
    for parallel in [false, true] {
        let (mut f, _, dst, _) = pipe_rig(None);
        f.plant.machine_mut(0).output.insert(PLATE, 5);
        f.plant.sync_ports();
        // Drain directly via machine_mut with NO manual sync_ports() afterward.
        assert_eq!(f.plant.machine_mut(0).output.extract(PLATE, 5), 5);
        if parallel {
            let st = f.tick_to_parallel(1_000, &ReversePages, 4).unwrap();
            assert_eq!(st.fallback_solves, 0);
        } else {
            f.tick_to(1_000).unwrap();
        }
        assert_eq!(
            dst.read().unwrap().count_of(PLATE),
            0,
            "parallel={parallel}"
        );
        assert_eq!(
            f.plant.machine(0).output.count(PLATE),
            0,
            "parallel={parallel}"
        );
    }
}

#[test]
fn machine_mut_input_fill_does_not_silently_lose_pipe_items() {
    for parallel in [false, true] {
        let (mut f, src, _, links) = pipe_rig(None);
        src.write().unwrap().give(Stack {
            item: ORE,
            count: 20,
        });
        // Fill input to capacity via machine_mut with NO manual sync_ports() afterward.
        assert_eq!(f.plant.machine_mut(0).input.insert(ORE, 100), 100);
        if parallel {
            let st = f.tick_to_parallel(50, &ReversePages, 4).unwrap();
            assert_eq!(st.fallback_solves, 0);
        } else {
            f.tick_to(50).unwrap();
        }
        let in_machine = f.plant.machine(0).input.count(ORE);
        let in_src = src.read().unwrap().count_of(ORE);
        let in_transit = links.read().unwrap().items[0].line.in_transit();
        // 100 consumed by batch 0 at t=0; remaining 20 conserved across src + belt + machine.
        assert_eq!(in_machine + in_src + in_transit, 20, "parallel={parallel}");
    }
}

#[test]
fn machine_mut_face_mode_change_applies_without_manual_sync() {
    for parallel in [false, true] {
        let (mut f, src, _, links) = pipe_rig(Some(2));
        src.write().unwrap().give(Stack {
            item: ORE,
            count: 10,
        });
        // Block incoming items on side 2 via machine_mut without manual sync_ports().
        f.plant.machine_mut(0).set_face_mode(2, FaceMode::Out);
        if parallel {
            let st = f.tick_to_parallel(500, &ReversePages, 4).unwrap();
            assert_eq!(st.fallback_solves, 0);
        } else {
            f.tick_to(500).unwrap();
        }
        let in_src = src.read().unwrap().count_of(ORE);
        let in_transit = links.read().unwrap().items[0].line.in_transit();
        assert_eq!(
            f.plant.machine(0).input.count(ORE),
            0,
            "parallel={parallel}"
        );
        assert_eq!(in_src + in_transit, 10, "parallel={parallel}");
    }
}

#[test]
fn dirty_port_refuses_stale_reads_and_writes_until_synced() {
    let mut f = Factory::new(flow_plant(200));
    let id = f.plant.add_machine(machine(3, 1, 0, 100));
    let face = f.machine_face(id, vec![PLATE]).unwrap();
    f.plant.machine_mut(id).output.insert(PLATE, 5);
    assert_eq!(face.read().unwrap().held(ORE), None);
    assert_eq!(face.read().unwrap().takeable(PLATE), None);
    assert!(face.write().unwrap().take(5, &|_| true).is_none());
    assert_eq!(
        face.write().unwrap().give(Stack {
            item: ORE,
            count: 3
        }),
        0
    );
    f.plant.sync_ports();
    assert_eq!(face.read().unwrap().takeable(PLATE), Some(5));
    assert_eq!(
        face.write().unwrap().give(Stack {
            item: ORE,
            count: 3
        }),
        3
    );
    assert_eq!(f.plant.machine(id).input.count(ORE), 3);
}

#[test]
fn flush_port_via_machine_read_invalidates_parallel_window_and_matches_serial() {
    let setup = || {
        let mut f = Factory::new(flow_plant(200));
        let mut m = machine(3, 1, 0, 1_000);
        m.input.insert(ORE, 100);
        m.set_order(stamp(), 10, 0).unwrap();
        let id = f.plant.add_machine(m);
        let face = f.machine_face(id, vec![PLATE]).unwrap();
        (f, id, face)
    };
    let (mut serial, sid, sface) = setup();
    let (mut par, pid, pface) = setup();

    serial.tick_to(2_000).unwrap();
    assert_eq!(
        par.tick_to_parallel(2_000, &ReversePages, 4)
            .unwrap()
            .fallback_solves,
        0
    );
    // Deliver a second batch's worth of ORE through the non-exposing face,
    // then read `plant.machine(id)` (triggering flush_port) before stepping again.
    let stack = Stack {
        item: ORE,
        count: 200,
    };
    assert_eq!(sface.write().unwrap().give(stack), 200);
    assert_eq!(pface.write().unwrap().give(stack), 200);
    assert_eq!(serial.plant.machine(sid).input.count(ORE), 200);
    assert_eq!(par.plant.machine(pid).input.count(ORE), 200);

    for t in [10_000, 10_001, 20_000, 35_000] {
        serial.tick_to(t).unwrap();
        assert_eq!(
            par.tick_to_parallel(t, &ReversePages, 4)
                .unwrap()
                .fallback_solves,
            0,
            "t={t}"
        );
        assert_eq!(*serial.plant.machine(sid), *par.plant.machine(pid), "t={t}");
    }
}
