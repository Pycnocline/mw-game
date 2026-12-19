//! 账本按区域拆分、合并一轮的耗时：`cargo run --release -p mw-mod-fluidfield --example shard_bench`。
//! 只用公开接口，可在改动前后分别运行对照。

use mw_fluidfield::{Field, FieldId, Ledger};
use mw_mod_fluidfield::{merge_ledgers, partition_ledger};
use std::time::Instant;

fn main() {
    for n in [1_000_i64, 10_000, 100_000] {
        let mut ledger = Ledger::new();
        for i in 0..n {
            let f = Field {
                id: FieldId {
                    x: i % 400 - 200,
                    z: i / 400 - 125,
                },
                fluid: "crude_oil".into(),
                reserve: 10_000,
                rate: 100,
            };
            ledger.draw(&f);
        }
        let rounds = 10;
        let t0 = Instant::now();
        for _ in 0..rounds {
            let shards = partition_ledger(&ledger, 4, 50);
            let merged = merge_ledgers(&shards);
            assert_eq!(merged.tracked_count(), ledger.tracked_count());
        }
        println!(
            "{n:>7} 块田: 拆分+合并 {:>10.1} µs",
            t0.elapsed().as_secs_f64() * 1e6 / f64::from(rounds)
        );
    }
}
