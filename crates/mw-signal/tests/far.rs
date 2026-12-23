//! 远处的电路和原点附近的同样推进，存盘读回不丢坐标。

use mw_coord::{coord3, shift, Coord, HORIZONTAL_LIMIT};
use mw_signal::{Cell, Circuit, Dir, Op, Part};

/// 一条线带一个非门和一个输出，整体平移到 `at`；返回每步输出的电平。
fn run(at: Cell) -> Vec<u8> {
    let not = Part::Gate {
        op: Op::Not,
        dir: Dir::East,
        delay: 3,
    };
    let mut circuit = Circuit::new();
    let spot = |x| shift(at, [x, 0, 0]);
    circuit.place(spot(-1), Some(Part::Source));
    for x in [0, 1, 3, 4] {
        circuit.place(spot(x), Some(Part::Wire { color: 0 }));
    }
    circuit.place(spot(2), Some(not));
    circuit.place(spot(5), Some(Part::Sink));
    let mut levels = Vec::new();
    for step in 0..40 {
        if step % 8 == 0 {
            circuit.set_source(spot(-1), if step % 16 == 0 { 15 } else { 0 });
        }
        circuit.step();
        levels.push(circuit.level(spot(5)));
        if step == 20 {
            circuit = Circuit::load(&circuit.save()).unwrap();
        }
    }
    levels
}

#[test]
fn far_circuits_match_the_origin() {
    let near = run(coord3([0; 3]));
    assert!(near.contains(&0) && near.iter().any(|&v| v > 0));
    let edge = Coord::try_from(HORIZONTAL_LIMIT).unwrap() - 16;
    for at in [[edge, 70, -edge], [-edge, 70, edge], [1_000_000, 0, 0]] {
        assert_eq!(run(at), near, "{at:?}");
    }
}
