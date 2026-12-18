//! By-product space cases from decision 0004.

mod common;

use common::*;
use mw_machine::*;

fn crusher(stone_cap: u32) -> Plant {
    let mut p = plant(100);
    let mut m = machine(3, 3, 0, 100_000);
    m.output.set_capacity(STONE, stone_cap);
    m.input.insert(ORE, 300);
    let recipe = Recipe {
        id: 2,
        min_tier: 0,
        inputs: vec![(ORE, 100)],
        outputs: vec![(DUST, 180), (STONE, 20)],
        fluids: Default::default(),
        modes: vec![Mode {
            duration_ms: 10_000,
            power: 20,
        }],
    };
    m.set_order(recipe, 3, 0).unwrap();
    p.add_machine(m);
    p
}

#[test]
fn byproduct_space_blocks_third_batch_until_taken() {
    let mut p = crusher(40);
    p.advance_to(0).unwrap();
    let m = p.machine(0);
    assert_eq!((m.batches().len(), m.input.count(ORE)), (2, 100));
    assert_eq!((m.output.reserved(STONE), m.output.count(STONE)), (40, 0));
    assert_eq!(m.status(), Status::Running);
    drop(m);
    p.advance_to(10_000).unwrap();
    let m = p.machine(0);
    assert_eq!((m.output.count(DUST), m.output.count(STONE)), (360, 40));
    assert_eq!((m.input.count(ORE), m.batches().len()), (100, 0));
    assert_eq!(m.status(), Status::Idle(Block::OutputFull(STONE)));
    assert_eq!(m.energy_used(), 400 * UNIT);
    drop(m);
    p.advance_to(15_000).unwrap();
    assert_eq!(p.machine_mut(0).extract(STONE, 20), 20);
    p.advance_to(15_000).unwrap();
    let m = p.machine(0);
    assert_eq!(
        (
            m.input.count(ORE),
            m.output.count(STONE),
            m.output.reserved(STONE)
        ),
        (0, 20, 20)
    );
    drop(m);
    p.advance_to(25_000).unwrap();
    let m = p.machine(0);
    assert_eq!(
        (
            m.output.count(DUST),
            m.output.count(STONE),
            m.output.reserved(STONE)
        ),
        (540, 40, 0)
    );
}

#[test]
fn roomy_output_runs_all_three_and_cancel_keeps_started_batches() {
    let mut p = crusher(60);
    p.advance_to(10_000).unwrap();
    let m = p.machine(0);
    assert_eq!((m.output.count(DUST), m.output.count(STONE)), (540, 60));
    let mut p = crusher(40);
    p.advance_to(5_000).unwrap();
    p.machine_mut(0).cancel_order();
    p.machine_mut(0).cancel_order();
    p.advance_to(10_000).unwrap();
    let m = p.machine(0);
    assert_eq!(
        (
            m.output.count(DUST),
            m.input.count(ORE),
            m.remaining_batches()
        ),
        (360, 100, 0)
    );
}
