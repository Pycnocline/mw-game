//! A fluid line between two machines: the pump's water reaches the electrolyzer.
mod common;
use common::*;
use mw_logistics::client::FluidLink;
use mw_logistics::fluid::{FluidLine, FluidSegment};
use mw_machine::*;

const WATER: FluidId = 1;
const HYDROGEN: FluidId = 2;
const OXYGEN: FluidId = 3;

fn recipe(id: u32, inputs: Vec<(FluidId, u32)>, outputs: Vec<(FluidId, u32)>) -> Recipe {
    Recipe {
        id,
        min_tier: 0,
        inputs: vec![],
        outputs: vec![],
        fluids: FluidIo {
            inputs,
            outputs,
            ..Default::default()
        },
        modes: vec![Mode {
            duration_ms: 2_000,
            power: 20,
        }],
    }
}

#[test]
fn water_runs_from_the_pump_through_a_line_into_the_electrolyzer() {
    let mut f = Factory::new(plant(1_000));
    let mut pump = machine(3, 1, 0, 100).with_tanks(&[], &[4_000]);
    pump.set_order(recipe(1, vec![], vec![(WATER, 1_000)]), 1_000, 0)
        .unwrap();
    let mut cell = machine(3, 1, 1, 100).with_tanks(&[4_000], &[4_000, 4_000]);
    cell.set_order(
        recipe(
            2,
            vec![(WATER, 1_000)],
            vec![(HYDROGEN, 800), (OXYGEN, 200)],
        ),
        1_000,
        0,
    )
    .unwrap();
    let (p, e) = (f.plant.add_machine(pump), f.plant.add_machine(cell));
    let link = FluidLink {
        line: FluidLine::new(vec![FluidSegment::tier(1); 3]),
        src: f.machine_tank(p, true, 0).unwrap(),
        dst: f.machine_tank(e, false, 0).unwrap(),
    };
    f.add_fluid_link(link);
    f.tick_to(30_000).unwrap();
    let hydrogen = f.machine_tank(e, true, 0).unwrap().read().unwrap().amount();
    let oxygen = f.machine_tank(e, true, 1).unwrap().read().unwrap().amount();
    assert!(hydrogen >= 3_200, "几批之后应有氢，现在 {hydrogen}");
    assert_eq!(hydrogen / 4, oxygen, "氢氧按 4 比 1");
    assert!(f.machine_tank(e, false, 0).is_some());
    assert!(f.machine_tank(99, true, 0).is_none());
}

#[test]
fn empty_fluid_line_wakes_when_its_source_has_stock() {
    let run = |steps: &[u64]| {
        let mut f = Factory::new(plant(100));
        let src = f
            .plant
            .add_machine(machine(3, 1, 0, 100).with_tanks(&[], &[1_000]));
        let id = f
            .plant
            .add_machine(machine(3, 1, 1, 100).with_tanks(&[1_000], &[1_000]));
        let tank = f.machine_tank(src, true, 0).unwrap();
        assert_eq!(tank.write().unwrap().fill(WATER, 1_000).unwrap(), 1_000);
        f.add_fluid_link(FluidLink {
            line: FluidLine::new(vec![FluidSegment::tier(0)]),
            src: tank,
            dst: f.machine_tank(id, false, 0).unwrap(),
        });
        for &ms in steps {
            f.tick_with_orders(f.plant.now_ms() + ms, |machine_id, machine| {
                (machine_id == id && machine.tanks_in[0].read().unwrap().amount() >= 1_000)
                    .then(|| (recipe(2, vec![(WATER, 1_000)], vec![(HYDROGEN, 800)]), 1))
            })
            .unwrap();
        }
        let state = f.plant.machine(id).capture();
        state
    };
    // 每 50 毫秒进 50 毫升，再经一段管道交付。
    assert!(run(&[1_049]).batches.is_empty());
    assert_eq!(run(&[1_050]).batches[0].progress_ms, 0);
    let done = run(&[3_050]);
    assert_eq!(done.tanks_out, [Some((HYDROGEN, 800))]);
    assert_eq!(done, run(&[50; 61]));
    assert_eq!(done, run(&[1, 37, 1_011, 1, 0, 2_000]));
}
