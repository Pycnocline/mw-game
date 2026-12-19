//! 通过真实命令布置一条箱间运输链。分开测准备、接线与第一次交付。
//! cargo run --release --locked -p mw-headless --example links -- 5000
#![deny(missing_docs)]
#![forbid(unsafe_code)]

use mw_mod_logistics::{LogisticsModule, LogisticsSnapshot, LOGISTICS_ID};
use mw_runtime::{ModuleSet, RawCmd, World, WorldConfig};
use std::time::Instant;

fn checkpoint(world: &World, links: usize, delivered: bool) -> u64 {
    let (_, state) = world.snapshot::<LogisticsSnapshot>().unwrap();
    assert_eq!(state.item_link_count, links);
    assert_eq!(state.chests.len(), links + 1);
    assert_eq!(state.lines.len(), links);
    assert_eq!(
        state.items_stored + state.items_in_transit,
        4 * links as u64
    );
    assert_eq!(
        state.chests.last().unwrap().total,
        if delivered { 4 } else { 0 }
    );
    world.digest()
}

fn main() {
    let n: usize = std::env::args()
        .nth(1)
        .map_or(5_000, |s| s.parse().unwrap());
    assert!((1..=i32::MAX as usize).contains(&n));
    let mut modules = ModuleSet::new();
    modules.add(LogisticsModule);
    let mut world = modules
        .build(WorldConfig {
            threads: 1,
            ..Default::default()
        })
        .unwrap();
    let mut op = 0;
    let mut submit = |command: String| {
        op += 1;
        world
            .submit(RawCmd {
                target: LOGISTICS_ID.into(),
                player: 1,
                op,
                expected_revision: world.revision(LOGISTICS_ID).unwrap(),
                payload: command.into_bytes(),
            })
            .unwrap();
    };
    let start = Instant::now();
    for x in 0..=n {
        submit(format!("chest_add {x} 0 0 8 64"));
        if x < n {
            submit(format!("chest_put {x} 0 0 1 4"));
        }
    }
    let prep = start.elapsed();
    let start = Instant::now();
    for x in 0..n {
        submit(format!("link_item {x} 0 0 {} 0 0 1 1", x + 1));
    }
    let build = start.elapsed();
    let placed = checkpoint(&world, n, false);
    world.advance(499).unwrap();
    let before = checkpoint(&world, n, false);
    let start = Instant::now();
    world.advance(1).unwrap();
    let arrival = start.elapsed();
    let after = checkpoint(&world, n, true);
    println!("links={n} prepare_us={} build_us={} arrival_us={} digest={placed:016x}/{before:016x}/{after:016x}",
        prep.as_micros(), build.as_micros(), arrival.as_micros());
}
