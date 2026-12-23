//! 聚合结果与「逐台、逐批」的参考实现逐项一致。参考实现只存在于测试里。

mod slow;

use mw_machine::{FluidIo, Mode, Recipe};
use mw_plant_line::{Conditions, Line, Port, Res, TICK_MS};
use slow::Slow;

fn recipe(id: u32, inputs: &[(u32, u32)], out: u32, ms: u64, power: u64) -> Recipe {
    Recipe {
        id,
        min_tier: 1,
        inputs: inputs.to_vec(),
        outputs: vec![(out, 2)],
        fluids: FluidIo::default(),
        modes: vec![Mode {
            duration_ms: ms,
            power,
        }],
    }
}

fn recipes() -> [Recipe; 6] {
    let mut melt = recipe(5, &[(10, 1)], 23, 250, 4);
    melt.fluids.outputs = vec![(1, 150), (2, 900)];
    let mut cast = recipe(6, &[], 24, 150, 1);
    cast.fluids.inputs = vec![(1, 100), (3, 70)];
    [
        recipe(1, &[(10, 1)], 20, 200, 3),
        recipe(2, &[(10, 2), (11, 1)], 21, 350, 5),
        recipe(3, &[(11, 3)], 20, 150, 0),
        // 吃前几道的产物，厂内接着加工。
        recipe(4, &[(20, 3)], 22, 100, 2),
        // 一批同时出固体和两种流体，其中一种厂内后道接着用。
        melt,
        cast,
    ]
}

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
        (self.0 >> 33) % n
    }
}

#[test]
fn random_scenarios_match_the_reference() {
    let recipes = recipes();
    for seed in 0..120 {
        let mut rng = Rng(seed);
        let (intake, output) = (1 + rng.below(200), 1 + rng.below(200));
        let buffer = 4 + rng.below(60);
        let port = |per_second| Port { per_second };
        let mut fast = Line::new(port(intake), port(output), buffer);
        let mut slow = Slow::new(intake, output, buffer);
        let mut conditions = Conditions::default();
        for step in 0..300 {
            match rng.below(8) {
                0 => {
                    let at = [rng.below(12) as mw_coord::Coord, 0, 0];
                    let r = &recipes[rng.below(6) as usize];
                    let id = fast.add_device(at, "tool", r, 0).unwrap();
                    slow.add_device(at, id, r);
                }
                1 => {
                    let at = [rng.below(12) as mw_coord::Coord, 0, 0];
                    assert_eq!(fast.remove_device(at), slow.remove_device(at));
                }
                2 => {
                    let (res, n) = match rng.below(3) {
                        2 => (Res::Fluid(3), rng.below(900)),
                        i => (Res::Item(10 + i as u32), rng.below(30)),
                    };
                    fast.offer(res, n);
                    slow.offer(res, n);
                }
                3 => {
                    conditions.power = rng.below(40);
                    conditions.open = Default::default();
                    let made = [Res::Item(20), Res::Item(23), Res::Fluid(2)];
                    let stuck = made.into_iter().filter(|_| rng.below(4) == 0);
                    conditions.held = stuck.collect();
                    for (id, _) in fast.groups() {
                        if rng.below(4) == 0 {
                            continue;
                        }
                        let locked = match rng.below(2) {
                            0 => vec![],
                            _ => vec![(Res::Item(30), 1 + rng.below(3))],
                        };
                        conditions.open.insert(id.clone(), locked);
                    }
                }
                _ => {}
            }
            let ticks = 1 + rng.below(4);
            fast.advance(ticks * TICK_MS, &conditions);
            for _ in 0..ticks {
                slow.step(&conditions);
            }
            assert_eq!(fast.ledger, slow.ledger, "seed {seed} step {step}");
            assert_eq!(
                slow::batches(&fast),
                slow.batches(),
                "seed {seed} step {step}"
            );
        }
    }
}

#[test]
fn step_size_does_not_matter_and_goods_are_conserved() {
    let run = |slice: u64| {
        let recipes = recipes();
        let mut line = Line::new(Port { per_second: 90 }, Port { per_second: 40 }, 64);
        let mut conditions = Conditions {
            power: 100,
            ..Conditions::default()
        };
        for x in 0..20 {
            let id = line.add_device([x, 0, 0], "tool", &recipes[0], 0).unwrap();
            conditions.open.insert(id, vec![]);
        }
        line.offer(Res::Item(10), 500);
        let mut left = 30_000;
        while left > 0 {
            let ms = slice.min(left);
            line.advance(ms, &conditions);
            left -= ms;
        }
        line.ledger
    };
    let whole = run(30_000);
    assert_eq!(whole, run(7));
    assert_eq!(whole, run(1_000));
    // 500 份原料，每批 1 份出 2 件，全部交付。
    assert_eq!(whole.delivered.get(&Res::Item(20)), Some(&1000));
    assert!(whole.stock.is_empty() && whole.ready.is_empty() && whole.reserved.is_empty());
}

#[test]
fn a_product_another_device_needs_stays_inside() {
    let recipes = recipes();
    let mut line = Line::new(Port { per_second: 1000 }, Port { per_second: 1000 }, 64);
    let mut conditions = Conditions {
        power: 100,
        ..Conditions::default()
    };
    for (x, r) in [(0, &recipes[0]), (1, &recipes[3])] {
        let id = line.add_device([x, 0, 0], "tool", r, 0).unwrap();
        conditions.open.insert(id, vec![]);
    }
    line.offer(Res::Item(10), 7);
    line.advance(20_000, &conditions);
    // 7 份原料出 14 件中间品；每 3 件一批、每批 2 件成品：4 批用掉 12 件，剩 2 件留在厂里。
    let item = |id| Res::Item(id);
    assert_eq!(line.ledger.delivered, [(item(22), 8)].into());
    assert_eq!(line.ledger.stock, [(item(20), 2)].into());
    // 拆掉后道，剩下的中间品从出料口出来。
    line.remove_device([1, 0, 0]);
    line.advance(1_000, &conditions);
    assert_eq!(line.ledger.delivered.get(&item(20)), Some(&2));
    assert!(line.ledger.stock.is_empty());
}

#[test]
fn shortage_goes_round_robin_and_removal_refunds() {
    let recipes = recipes();
    let mut line = Line::new(Port { per_second: 1000 }, Port { per_second: 1000 }, 1000);
    let mut conditions = Conditions {
        power: 1000,
        ..Conditions::default()
    };
    let mut ids = Vec::new();
    for x in 0..10 {
        let r = &recipes[usize::from(x >= 5)];
        let id = line.add_device([x, 0, 0], "tool", r, 0).unwrap();
        conditions.open.insert(id.clone(), vec![]);
        ids.push(id);
    }
    line.offer(Res::Item(10), 7);
    line.offer(Res::Item(11), 9);
    line.advance(TICK_MS, &conditions);
    let busy = |line: &Line, i: usize| line.group(&ids[i]).unwrap().busy();
    // 轮流：甲 1、乙 2、甲 1、乙 2、甲 1。
    assert_eq!((busy(&line, 0), busy(&line, 5)), (3, 2));
    for x in 0..4 {
        line.remove_device([x, 0, 0]);
    }
    assert_eq!(busy(&line, 4), 1);
    assert_eq!(line.ledger.stock.get(&Res::Item(10)), Some(&2));
}
