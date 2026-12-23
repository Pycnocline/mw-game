//! 与逐步从头重算的朴素模型对照：随机摆拆、换设置、改信号源，两边每一步都要一致。

use mw_coord::coord;
use mw_signal::{Activity, Cell, Circuit, Dir, Op, Part};
use std::collections::{BTreeMap, BTreeSet};

mod naive;
use naive::{add, Model};

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }

    fn cell(&mut self, side: u64) -> Cell {
        [
            coord(self.below(side) as i32 - 3),
            coord(self.below(2) as i32 - 1),
            coord(self.below(side) as i32 - 3),
        ]
    }

    fn part(&mut self) -> Option<Part> {
        Some(match self.below(14) {
            0 | 1 => return None,
            2..=5 => Part::Wire {
                color: self.below(2) as u8,
            },
            6 => Part::Source,
            7 => Part::Sink,
            12 | 13 => Part::Port {
                outs: self.below(64) as u8,
                ins: self.below(64) as u8,
            },
            _ => Part::Gate {
                op: Op::ALL[self.below(7) as usize],
                dir: Dir::ALL[self.below(4) as usize],
                delay: 1 + self.below(8) as u8,
            },
        })
    }
}

/// 自振电路：反相器的输出绕回背面，每步都翻转。
fn oscillator(at: Cell) -> Vec<(Cell, Part)> {
    let gate = Part::Gate {
        op: Op::Not,
        dir: Dir::East,
        delay: 1,
    };
    let ring = [[1, 0, 0], [1, 0, 1], [0, 0, 1], [-1, 0, 1], [-1, 0, 0]];
    let wires = ring.map(|d| (add(at, d), Part::Wire { color: 0 }));
    wires.into_iter().chain([(at, gate)]).collect()
}

fn run(seed: u64, side: u64, steps: u32, edits: u64) {
    let mut rng = Rng(seed);
    let (mut real, mut model) = (Circuit::new(), Model::default());
    let mut swept = false;
    // 中途撤掉自振电路，两种算法来回切换。
    let clocks: Vec<_> = (0..if side < 12 { 0 } else { 150 })
        .flat_map(|i| oscillator([100 + i % 15 * 4, 0, i / 15 * 4]))
        .collect();
    for step in 0..steps {
        let burst = if step == 0 {
            side * side
        } else {
            rng.below(edits + 1)
        };
        let edited_before: BTreeMap<Cell, u8> =
            model.parts.keys().map(|&c| (c, model.level(c))).collect();
        // 同一步内可以多次改同一格，也常有拆了又原样摆回的。
        let mut batch = Vec::new();
        for _ in 0..burst {
            let c = rng.cell(side);
            if rng.below(4) == 0 {
                batch.push((c, None));
                batch.push((c, model.parts.get(&c).copied()));
            } else {
                batch.push((c, rng.part()));
            }
        }
        match step {
            10 => batch.extend(clocks.iter().map(|&(c, p)| (c, Some(p)))),
            30 => batch.extend(clocks.iter().map(|&(c, _)| (c, None))),
            _ => {}
        }
        for &(c, p) in &batch {
            // 读强度前提早生效，不该改变结果。
            if rng.below(16) == 0 {
                real.settle();
            }
            real.place(c, p);
            model.place(c, p);
        }
        let sources: Vec<Cell> = model
            .parts
            .iter()
            .filter(|(_, p)| **p == Part::Source)
            .map(|(c, _)| *c)
            .collect();
        for c in sources {
            if rng.below(4) == 0 {
                let level = rng.below(16) as u8;
                assert!(real.set_source(c, level));
                model.out.insert(c, level);
            }
        }
        let ports: Vec<_> = model.port_out.keys().copied().collect();
        for (c, f) in ports {
            if rng.below(4) == 0 {
                let level = rng.below(16) as u8;
                assert!(real.set_port(c, f, level));
                model.port_out.insert((c, f), level);
            }
        }
        // 活动记录不进存档：读档后宿主本来就要重画。
        let reloaded = rng.below(9) == 0;
        if reloaded {
            let bytes = real.save();
            real = Circuit::load(&bytes).unwrap();
            assert_eq!(real.save(), bytes, "种子 {seed} 第 {step} 步存档往返");
        }
        assert_eq!(
            real.step(),
            model.step(),
            "种子 {seed} 第 {step} 步变化清单"
        );
        assert_eq!(
            real.port_changes(),
            model.port_changes,
            "种子 {seed} 第 {step} 步端口变化"
        );
        for (&(c, f), &v) in &model.port_in {
            assert_eq!(real.port_input(c, f), v);
        }
        // 没被改过、强度变了的件必须出现在活动记录里。
        let seen: BTreeSet<Cell> = real.take_activity().iter().map(|a| a.cell).collect();
        for (c, p) in &model.parts {
            let moved = edited_before.get(c).is_some_and(|&v| v != model.level(*c));
            let wire = matches!(p, Part::Wire { .. } | Part::Port { .. });
            if moved && !wire && !reloaded && !batch.iter().any(|b| b.0 == *c) {
                assert!(seen.contains(c), "种子 {seed} 第 {step} 步漏报 {c:?}");
            }
        }
        swept |= real.stats().sweeping;
        for (&c, &p) in &model.parts {
            assert_eq!(real.part(c), Some(p));
            assert_eq!(
                real.level(c),
                model.level(c),
                "种子 {seed} 第 {step} 步 {c:?} {p:?}"
            );
        }
        assert_eq!(real.parts().len(), model.parts.len());
    }
    assert_eq!(swept, side >= 12, "只有带自振电路的大图走全算");
    assert!(!real.stats().sweeping, "撤掉自振后回到按名单算");
}

#[test]
fn random_small_circuits_match_the_model() {
    for seed in 1..=300 {
        run(seed * 7919, 6, 60, 6);
    }
}

#[test]
fn random_large_circuits_match_the_model_in_both_modes() {
    for seed in 1..=6 {
        run(seed * 104_729, 16, 45, 30);
    }
}

#[test]
fn steady_flipping_is_reported_once_and_again_when_it_stops() {
    let mut c = Circuit::new();
    for (at, p) in oscillator([0, 0, 0]) {
        c.place(at, Some(p));
    }
    let run = |c: &mut Circuit| {
        for _ in 0..5 {
            c.step();
        }
        c.take_activity()
    };
    let gate = Activity {
        cell: [0, 0, 0],
        busy: true,
    };
    assert_eq!(run(&mut c), [gate]);
    assert_eq!(run(&mut c), []);
    c.place([-1, 0, 0], None);
    run(&mut c);
    let rest = run(&mut c);
    assert!(rest.iter().all(|a| !a.busy) && c.is_idle() && !c.has_activity());
}
