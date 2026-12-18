use mw_logistics::belt::{Line, Segment};
use mw_logistics::grid::{Granted, MotorPort};
use mw_logistics::pump::{Drive, Pump};
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::{Blocked, Stack};
use mw_power::*;

fn grid(output: Power) -> Grid {
    let source = Source {
        port: Port {
            node: 0,
            tier: 0,
            width: 1,
            seq: 0,
        },
        kind: SourceKind::Free,
        priority: 0,
        max_output: 10,
    };
    let mut g = Grid::new(GridSpec {
        nodes: 1,
        sources: vec![source],
        ..GridSpec::default()
    });
    g.set_free_output(0, output);
    g
}

fn motor() -> MotorPort {
    MotorPort {
        port: Port {
            node: 0,
            tier: 0,
            width: 1,
            seq: 1,
        },
        min_tier: 0,
    }
}

fn stocked() -> Chest {
    let mut c = Chest::new(4, 64);
    c.give(Stack { item: 1, count: 20 });
    c
}

#[test]
fn powered_motor_pulls_and_unpowered_motor_leaves_stock_alone() {
    for (output, expect) in [(10, Ok(4)), (1, Err(Blocked::NoPower))] {
        let g = grid(output);
        let alloc = g.allocate(&GreedyAllocator, &[motor().load(7)]);
        let mut grant = Granted::from_allocation(&alloc, 7);
        let (mut src, mut pump, mut line) = (
            stocked(),
            Pump::new(Drive::Motor),
            Line::new(vec![Segment::FAST; 2]),
        );
        let r = pump.pulse(&mut line, &mut src, &mut grant).map(|s| s.count);
        assert_eq!(r, expect);
        assert_eq!(src.total(), if r.is_ok() { 16 } else { 20 });
    }
}

#[test]
fn one_grant_pays_for_one_pulse_only() {
    let g = grid(10);
    let alloc = g.allocate(&GreedyAllocator, &[motor().load(1)]);
    let mut grant = Granted::from_allocation(&alloc, 1);
    let (mut src, mut pump, mut line) = (
        stocked(),
        Pump::new(Drive::Motor),
        Line::new(vec![Segment::FAST; 2]),
    );
    assert!(pump.pulse(&mut line, &mut src, &mut grant).is_ok());
    let mut dst = Chest::new(4, 64);
    line.advance(500, &mut mw_logistics::store::Nothing, &mut dst);
    assert_eq!(
        pump.pulse(&mut line, &mut src, &mut grant),
        Err(Blocked::NoPower)
    );
}
