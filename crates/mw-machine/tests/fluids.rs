//! Fluid tanks: batches draw fluid at start, reserve room, and deliver at the end.
mod common;
use common::*;
use mw_machine::*;

const WATER: FluidId = 1;
const HYDROGEN: FluidId = 2;
const OXYGEN: FluidId = 3;

fn split() -> Recipe {
    Recipe {
        id: 7,
        min_tier: 0,
        inputs: vec![],
        outputs: vec![],
        fluids: FluidIo {
            inputs: vec![(WATER, 1_000)],
            outputs: vec![(HYDROGEN, 800), (OXYGEN, 200)],
            ..Default::default()
        },
        modes: vec![Mode {
            duration_ms: 4_000,
            power: 20,
        }],
    }
}

fn electrolyzer() -> Machine {
    machine(3, 2, 0, 100).with_tanks(&[4_000], &[1_000, 1_000])
}

#[test]
fn water_splits_into_two_gases_and_nothing_is_lost() {
    let mut p = plant(100);
    let mut m = machine(3, 2, 0, 100).with_tanks(&[4_000], &[2_000, 2_000]);
    m.tanks_in[0].write().unwrap().fill(WATER, 2_500).unwrap();
    m.set_order(split(), 5, 0).unwrap();
    p.add_machine(m);
    p.advance_to(20_000).unwrap();
    let m = p.machine(0);
    // Two batches of water were available; the third lacked 500 ml.
    assert_eq!(m.tanks_in[0].read().unwrap().amount(), 500);
    assert_eq!(
        m.tanks_out[0].read().unwrap().contents(),
        Some((HYDROGEN, 1_600))
    );
    assert_eq!(
        m.tanks_out[1].read().unwrap().contents(),
        Some((OXYGEN, 400))
    );
}

#[test]
fn output_tank_room_limits_new_batches() {
    let mut m = electrolyzer();
    m.tanks_in[0].write().unwrap().fill(WATER, 4_000).unwrap();
    m.set_order(split(), 9, 0).unwrap();
    // The hydrogen tank holds 1,000 ml: one batch of 800 fits, a second does not.
    assert_eq!(m.startable(), Ok(1));
}

#[test]
fn another_fluid_in_the_tank_blocks_the_recipe() {
    let mut m = electrolyzer();
    m.tanks_in[0].write().unwrap().fill(OXYGEN, 4_000).unwrap();
    m.set_order(split(), 1, 0).unwrap();
    assert_eq!(m.startable(), Err(Block::MissingFluid(WATER)));
    // 说清罐里被什么占着，而不是只说缺水。
    assert_eq!(m.diagnose(&[]), mw_machine::Diagnosis::TankOccupied(OXYGEN));
}

#[test]
fn a_running_batch_keeps_its_water_for_dismantling() {
    let mut p = plant(100);
    let mut m = electrolyzer();
    m.tanks_in[0].write().unwrap().fill(WATER, 1_000).unwrap();
    m.set_order(split(), 1, 0).unwrap();
    p.add_machine(m);
    p.advance_to(1_000).unwrap();
    assert_eq!(p.machine(0).fluids(), vec![(WATER, 1_000)]);
}
