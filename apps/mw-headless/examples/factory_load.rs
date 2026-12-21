//! 工厂读档、区块装载、电缆编辑与光伏逐秒推进的规模曲线，走真实方块与生产接线入口。
//! cargo run --release --locked -p mw-headless --example factory_load -- --cables 1000,10000,100000
//! `--repeat 7` 设每项次数。每项报告中位数、最大值和分配次数；`digest` 在同规模不同版本间应相同。
#![deny(missing_docs, unsafe_code)]

mod scale_curve {
    pub(super) mod alloc;
}
mod factory_site {
    pub(crate) mod layout;
}

use factory_site::layout::{cable, Site, ROW};
use mw_world::{BlockPos, AIR};
use scale_curve::alloc;
use std::time::Instant;

#[global_allocator]
static GLOBAL: alloc::CountingAlloc = alloc::CountingAlloc;

struct Row {
    samples: Vec<u128>,
    allocs: alloc::Counts,
}

impl Row {
    fn new() -> Self {
        Self {
            samples: Vec::new(),
            allocs: alloc::Counts::default(),
        }
    }

    /// 末次运行另计分配，计数开关不进入前面的耗时样本。
    fn run(&mut self, last: bool, f: impl FnOnce()) {
        if last {
            alloc::start();
            f();
            self.allocs = alloc::stop();
        } else {
            let start = Instant::now();
            f();
            self.samples.push(start.elapsed().as_nanos());
        }
    }

    fn print(mut self, cables: usize, name: &str) {
        self.samples.sort_unstable();
        let n = self.samples.len();
        println!(
            "{cables:>7} {name:<18} p50_us={:<10} max_us={:<10} allocs={:<8} bytes={:<10} live={}",
            self.samples[n / 2] / 1000,
            self.samples[n - 1] / 1000,
            self.allocs.allocs,
            self.allocs.bytes,
            self.allocs.live
        );
    }
}

/// 每次先改再复原，两步各记一次。
fn edits(
    site: &mut Site,
    repeat: usize,
    name: &str,
    cells: impl Fn(usize, &Site) -> Vec<BlockPos>,
) {
    let (mut cut, mut mend) = (Row::new(), Row::new());
    for i in 0..=repeat {
        let cells = cells(i, site);
        let old: Vec<_> = cells.iter().map(|&p| site.world.block_or_air(p)).collect();
        for (&p, &b) in cells.iter().zip(&old) {
            let new = if b == AIR { site.ids.cable } else { AIR };
            site.world.set_block(p, new);
        }
        cut.run(i == repeat, || site.settle());
        for (&p, &b) in cells.iter().zip(&old) {
            site.world.set_block(p, b);
        }
        mend.run(i == repeat, || site.settle());
    }
    cut.print(site.rows * ROW, &format!("{name}_apply"));
    mend.print(site.rows * ROW, &format!("{name}_undo"));
}

fn case(cables: usize, repeat: usize) {
    let mut row = Row::new();
    let mut kept = None;
    for i in 0..=repeat.min(3) {
        let (mut site, events) = Site::world(cables);
        row.run(i == repeat.min(3), || site.install(&events));
        kept = Some(site);
    }
    row.print(cables, "restore");
    let mut site = kept.unwrap();
    let rows = site.rows;
    println!("{cables:>7} digest restore={:016x}", site.digest());

    // 每次换一排，避免只命中同一处缓存。
    let pick = |i: usize| (i * 7 + 3) % rows;
    let mut same = Row::new();
    let mut away = Row::new();
    for i in 0..=repeat {
        let at = cable(pick(i), 50);
        site.reload(at, |_| {});
        same.run(i == repeat, || site.settle());
        let block = site.ids.cable;
        site.reload(at, |c| {
            c.set(at.local(), AIR);
        });
        away.run(i == repeat, || site.settle());
        site.world.set_block(at, block);
        site.settle();
    }
    same.print(cables, "chunk_same");
    away.print(cables, "chunk_changed");
    edits(&mut site, repeat, "through", |i, _| {
        vec![cable(pick(i), 53)]
    });
    edits(&mut site, repeat, "extend", |i, _| {
        vec![cable(pick(i), ROW)]
    });
    edits(&mut site, repeat, "tee", |i, _| {
        vec![cable(pick(i), 53).offset([0, 0, 1])]
    });
    edits(&mut site, repeat, "batch3", |i, _| {
        (0..3).map(|k| cable(pick(i), ROW + k)).collect()
    });
    edits(&mut site, repeat, "panel", |i, _| {
        vec![cable(pick(i), 15).offset([0, 1, 0])]
    });
    println!("{cables:>7} digest edits={:016x}", site.digest());

    // 日出时每秒出力都变，正午不变。
    for (name, from) in [
        ("sunrise_1s", 60_000),
        ("noon_1s", 300_000),
        ("night_1s", 800_000),
    ] {
        let now = site.shop.now_ms();
        site.shop.advance(from - now).unwrap();
        let mut row = Row::new();
        for i in 0..=repeat {
            row.run(i == repeat, || site.shop.advance(1000).unwrap());
        }
        row.print(cables, name);
        println!("{cables:>7} digest {name}={:016x}", site.digest());
    }
}

fn main() {
    let (mut sizes, mut repeat) = (vec![1_000, 10_000], 7);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let value = args.next().unwrap_or_else(|| panic!("{arg} 缺少参数"));
        match arg.as_str() {
            "--cables" => sizes = value.split(',').map(|s| s.parse().unwrap()).collect(),
            "--repeat" => repeat = value.parse().unwrap(),
            _ => panic!("未知参数 {arg}"),
        }
    }
    assert!(repeat > 0 && sizes.iter().all(|n| *n >= ROW));
    for n in sizes {
        case(n, repeat);
    }
}
