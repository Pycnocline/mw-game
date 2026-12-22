//! 芯片推进的耗时：一直在动的芯片，按每 50 毫秒 20 小步算。先单独测芯片，再测整个站点。
//! 运行：`cargo run --release -p mw-headless --example signal_chip`

use mw_circuit::{ChipSource, Gate, Look, Piece, Site, STEP_MS};
use mw_signal::{Chip, Design, Dir, Op, Part};
use std::sync::Arc;
use std::time::Instant;

fn main() {
    // 每组一个自振电路，反相器的输出绕回背面，环上另挂一个跟着翻转的元件。
    let mut parts = Vec::new();
    for row in 0..16 {
        for col in 0..16 {
            let at = |x: i32, z: i32| [col * 5 + x, 0, row * 4 + z];
            let gate = |op, dir| Part::Gate { op, dir, delay: 1 };
            parts.push((at(1, 0), gate(Op::Not, Dir::East)));
            parts.push((at(1, 2), gate(Op::Pass, Dir::South)));
            for (x, z) in [(0, 0), (0, 1), (1, 1), (2, 1), (2, 0)] {
                parts.push((at(x, z), Part::Wire { color: 0 }));
            }
        }
    }
    let design = Arc::new(Design::compile(&parts).unwrap());
    println!("{} 格，{} 个元件", parts.len(), design.gates());
    for copies in [1, 100, 1000] {
        let mut chips = vec![Chip::new(design.clone()); copies];
        let mut spent = Vec::new();
        for _ in 0..100 {
            let t = Instant::now();
            let ran: u32 = chips.iter_mut().map(|c| c.run(20)).sum();
            spent.push(t.elapsed());
            assert_eq!(ran, 20 * copies as u32, "芯片应当一直在动");
        }
        spent.sort_unstable();
        println!("{copies} 片：中位 {:?}，最慢 {:?}", spent[50], spent[99]);
    }
    for copies in [1, 100, 1000] {
        site(copies);
    }
}

/// 整个站点：芯片排成行，每片的输出隔着两格线接下一片的输入，边上各挂一盏灯。
fn site(copies: i32) {
    let gate = |g, front| Piece::Gate(g, Look::Off, front);
    let wire = Piece::Wire(0);
    let mut site = Site::new();
    // 正面朝西，信号向东。60 格宽、16 排自振电路，每排 12 组；第一组接两只引脚。
    for i in 0..12 * 16 {
        let at = |x: i32, z: i32| [i % 12 * 5 + 1 + x, 0, i / 12 * 4 + z];
        for (x, z, p) in [
            (1, 0, gate(Gate::Inverter, 3)),
            (1, 2, gate(Gate::Delay(1), 0)),
            (0, 0, wire),
            (0, 1, wire),
            (1, 1, wire),
            (2, 1, wire),
            (2, 0, wire),
        ] {
            site.edit(at(x, z), Some(p));
        }
    }
    site.edit([0, 0, 1], Some(gate(Gate::Pin, 3)));
    site.edit([4, 0, 0], Some(gate(Gate::Pin, 3)));
    let chip = |i: i32| [i % 32 * 3, 10, i / 32 * 2];
    let blank = Piece::Chip {
        set: false,
        front: 0,
    };
    for i in 0..copies {
        let [x, y, z] = chip(i);
        site.edit([x, y, z], Some(blank));
        site.edit([x + 1, y, z], Some(wire));
        site.edit([x + 2, y, z], Some(wire));
        site.edit([x + 1, y + 1, z], Some(Piece::Lamp(Look::Off)));
    }
    let area = ChipSource::Area([0, 0, 0], [60, 0, 63]);
    let t = Instant::now();
    site.fill(chip(0), area).unwrap();
    let pack = t.elapsed();
    let t = Instant::now();
    for i in 1..copies {
        site.fill(chip(i), ChipSource::Copy(chip(0))).unwrap();
    }
    let copy = t.elapsed() / (copies - 1).max(1) as u32;
    // 原电路拆掉，只剩芯片。
    for i in 0..61 * 64 {
        site.edit([i % 61, 0, i / 61], None);
    }
    let mut spent = Vec::new();
    for step in 0..300 {
        let t = Instant::now();
        let out = site.advance(step * STEP_MS, &[]);
        for (c, p) in out.writes {
            site.edit(c, Some(p));
        }
        spent.push(t.elapsed());
    }
    let mut spent = spent.split_off(100);
    spent.sort_unstable();
    let t = Instant::now();
    let bytes = site.save().map_or(0, |b| b.len());
    println!(
        "站点 {copies} 片：每步中位 {:?}，最慢 {:?}；封装 {pack:?}，拷贝每片 {copy:?}，存档 {:?}、{} KB",
        spent[100],
        spent[199],
        t.elapsed(),
        bytes / 1024
    );
}
