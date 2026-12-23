//! 比较固定物理步下的掉落合并。初始化、复制与校验在计时外。
//! cargo test --release --locked -p mw-drops --test merge_cost -- --ignored --nocapture
use mw_coord::Coord;
use mw_drops::{Drops, Field};
use std::time::Instant;

struct Floor;
impl Field for Floor {
    fn solid(&self, p: [Coord; 3]) -> bool {
        p[1] < 0
    }
    fn wet(&self, _: [Coord; 3]) -> bool {
        false
    }
    fn flow(&self, _: [Coord; 3]) -> [f32; 2] {
        [0.; 2]
    }
}

fn setup(n: usize, case: &str) -> Drops {
    let mut d = Drops::new();
    for i in 0..n {
        let scale = if case == "cluster" { 0.17 } else { 1.25 };
        let pos = [
            (i % 32) as f32 * scale - 16.,
            0.15,
            (i / 32) as f32 * scale - 8.,
        ];
        let item = if case == "kinds" { (i % 19) as u32 } else { 1 };
        let count = if case == "full" {
            64
        } else {
            1 + (i % 9) as u32
        };
        d.spawn(pos, [0.; 3], item, count, 0.);
    }
    d
}

#[test]
#[ignore = "性能对照，使用优化构建单独运行"]
fn merge_cost() {
    println!("count,case,avg_ns,p99_ns,live,checksum");
    for n in [16, 64, 128, 512] {
        for case in ["spread", "kinds", "cluster", "full"] {
            let template = setup(n, case);
            let total: u32 = template.iter().map(|d| d.count).sum();
            let mut times = Vec::new();
            let mut last = Drops::new();
            for i in 0..440 {
                let mut d = template.clone();
                let timer = Instant::now();
                d.tick(1. / 64., &Floor, &|_| 64);
                let ns = timer.elapsed().as_nanos();
                if i >= 40 {
                    times.push(ns);
                }
                assert_eq!(d.iter().map(|d| d.count).sum::<u32>(), total);
                last = d;
            }
            times.sort_unstable();
            let hash = last
                .to_bytes()
                .iter()
                .fold(0u64, |h, &b| h.wrapping_mul(31).wrapping_add(u64::from(b)));
            let mean = times.iter().sum::<u128>() as f64 / times.len() as f64;
            println!(
                "{n},{case},{mean:.2},{},{},{hash:016x}",
                times[395],
                last.len()
            );
        }
    }
}
