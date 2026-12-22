//! 大规模电路测速：`cargo run --release -p mw-headless --example signal_scale`。只算电路，不含世界写入与画面。

use mw_signal::{Cell, Circuit, Dir, Op, Part};
use std::time::Instant;

const WIRE: Part = Part::Wire { color: 0 };

fn gate(op: Op, delay: u8) -> Part {
    let dir = Dir::East;
    Part::Gate { op, dir, delay }
}

/// 一组八个元件：一个自振的反相器带一串七个元件和一个受控端，元件之间各隔两格线。
fn bank(c: &mut Circuit, at: Cell, live: bool) {
    let cell = |dx: i32, dz: i32| [at[0] + dx, at[1], at[2] + dz];
    c.place(
        cell(0, 0),
        Some(gate(if live { Op::Not } else { Op::Pass }, 1)),
    );
    for (x, z) in [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (2, 0)] {
        c.place(cell(x, z), Some(WIRE));
    }
    for i in 0..7 {
        c.place(cell(3 + i * 3, 0), Some(gate(Op::Pass, 1)));
        c.place(cell(4 + i * 3, 0), Some(WIRE));
        c.place(cell(5 + i * 3, 0), Some(WIRE));
    }
    c.place(cell(24, 0), Some(Part::Sink));
}

fn measure(name: &str, elements: i32, live_every: i32) {
    let mut c = Circuit::new();
    for i in 0..elements / 8 {
        bank(
            &mut c,
            [i % 64 * 28, i / 4096 * 2, i / 64 % 64 * 3],
            i % live_every == 0,
        );
    }
    let t = Instant::now();
    c.step();
    let build = t.elapsed();
    for _ in 0..40 {
        c.step();
    }
    let mut ms: Vec<f64> = (0..200)
        .map(|_| {
            let t = Instant::now();
            std::hint::black_box(c.step());
            t.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    ms.sort_by(f64::total_cmp);
    let s = c.stats();
    println!(
        "{name}：元件 {}，网 {}，建网 {build:.1?}，每步中位 {:.3} ms、p99 {:.3} ms，全算 {}",
        s.drivers, s.nets, ms[100], ms[198], s.sweeping
    );
}

/// 蛇形长线：只有一条路，从正中剪断是切网的最坏情况。
fn snake(side: i32) {
    let mut c = Circuit::new();
    let mut len = 0;
    for z in 0..side {
        let turn = if z % 4 == 1 { side - 1 } else { 0 };
        for x in 0..side {
            if z % 2 == 0 || x == turn {
                c.place([x, 0, z], Some(WIRE));
                len += 1;
            }
        }
    }
    let t = Instant::now();
    c.step();
    let build = t.elapsed();
    let mut edit = |at: Cell, p| {
        let t = Instant::now();
        c.place(at, p);
        c.step();
        t.elapsed()
    };
    let mid = [side / 2, 0, side / 4 * 2];
    let (end, cut, join) = (
        edit([3, 0, 0], None),
        edit(mid, None),
        edit(mid, Some(WIRE)),
    );
    println!(
        "蛇形线 {len} 格：建网 {build:.1?}，剪线头 {end:.1?}，正中剪断 {cut:.1?}，接回 {join:.1?}"
    );
}

fn main() {
    measure("每步全翻转", 10_000, 1);
    measure("每步全翻转", 100_000, 1);
    measure("每步全翻转", 1_000_000, 1);
    measure("百分之一在动", 100_000, 100);
    measure("百分之一在动", 1_000_000, 100);
    snake(300);
    snake(1000);
}
