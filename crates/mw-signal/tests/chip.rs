//! 芯片与摆进同样件的逐格电路对照，每一步的输出都要一致。

use mw_coord::{coord, Coord};
use mw_signal::{Cell, Chip, Circuit, Design, Dir, Op, Part};
use std::sync::Arc;

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

fn board(r: &mut Rng, side: Coord) -> Vec<(Cell, Part)> {
    let mut parts = Vec::new();
    for x in 0..side {
        for y in 0..2 {
            for z in 0..side {
                let part = match r.below(16) {
                    0..=2 => continue,
                    3..=7 => Part::Wire {
                        color: r.below(2) as u8,
                    },
                    8 => Part::Source,
                    9 => Part::Sink,
                    _ => Part::Gate {
                        op: Op::ALL[r.below(7) as usize],
                        dir: Dir::ALL[r.below(4) as usize],
                        delay: 1 + r.below(8) as u8,
                    },
                };
                parts.push(([x, y, z], part));
            }
        }
    }
    parts
}

fn cells(parts: &[(Cell, Part)], want: Part) -> Vec<Cell> {
    let of = parts.iter().filter(|p| p.1 == want);
    of.map(|p| p.0).collect()
}

#[test]
fn a_chip_matches_the_same_parts_on_the_ground() {
    let (mut idle, mut busy) = (0, 0);
    for seed in 1..=400 {
        let mut r = Rng(seed * 7919);
        let side = 2 + r.below(9) as i32;
        let mut parts = board(&mut r, coord(side));
        let mut ground = Circuit::new();
        for &(c, p) in &parts {
            ground.place(c, Some(p));
        }
        let (ins, outs) = (cells(&parts, Part::Source), cells(&parts, Part::Sink));
        parts.reverse();
        let design = Arc::new(Design::compile(&parts).unwrap());
        assert_eq!((design.inputs(), design.outputs()), (ins.len(), outs.len()));
        let mut chip = Chip::new(design.clone());
        for step in 0..160 {
            // 前半段常改输入，后半段放着不动，好走到静止。
            if step < 80 && r.below(4) == 0 && !ins.is_empty() {
                let pin = r.below(ins.len() as u64) as usize;
                let level = [0, 15, r.below(16) as u8][r.below(3) as usize];
                ground.set_source(ins[pin], level);
                chip.set_input(pin, level);
            }
            ground.step();
            chip.run(1);
            for (pin, &c) in outs.iter().enumerate() {
                assert_eq!(
                    chip.output(pin),
                    ground.level(c),
                    "种子 {seed} 第 {step} 步"
                );
            }
            if r.below(30) == 0 {
                let back = Chip::load(design.clone(), &chip.save()).unwrap();
                assert_eq!(back, chip);
                chip = back;
            }
        }
        if chip.is_idle() {
            idle += 1;
        } else {
            busy += 1;
        }
    }
    assert!(idle > 50 && busy >= 5, "静止 {idle}、在动 {busy}");
}

#[test]
fn a_still_chip_costs_nothing_until_an_input_moves() {
    let not = Part::Gate {
        op: Op::Not,
        dir: Dir::East,
        delay: 3,
    };
    let parts = [
        ([0, 0, 0], Part::Source),
        ([1, 0, 0], not),
        ([2, 0, 0], Part::Sink),
    ];
    let mut chip = Chip::new(Arc::new(Design::compile(&parts).unwrap()));
    assert!(chip.run(400) < 20);
    assert_eq!((chip.output(0), chip.run(400)), (15, 0));
    chip.set_input(0, 15);
    chip.run(3);
    assert_eq!(chip.output(0), 15);
    chip.run(1);
    assert_eq!(chip.output(0), 0);
}

#[test]
fn bad_drawings_and_states_are_refused() {
    let wire = Part::Wire { color: 0 };
    assert!(Design::compile(&[([0; 3], wire), ([0; 3], Part::Sink)]).is_err());
    let port = Part::Port { outs: 1, ins: 0 };
    assert!(Design::compile(&[([0; 3], port)]).is_err());
    let design = Arc::new(Design::compile(&[([0; 3], Part::Source)]).unwrap());
    assert!(Chip::load(design.clone(), &[0]).is_err());
    assert!(Chip::load(design.clone(), &[0, 16]).is_err());
    assert!(Chip::load(design, &[0, 15]).is_ok());
}
