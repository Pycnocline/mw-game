#![cfg(feature = "factory")]
//! 请求桌与调度账本。每个节点每秒最多发一个包（4 件），货在管里每格走 1 秒。

mod route_fixture;
use mw_mod_logistics::site::Failure;
use route_fixture::{at, build};

fn line(far: &str) -> route_fixture::Fx {
    build(&[
        (at(0, 1), "base:chest"),
        (at(1, 1), "base:route_node"),
        (at(2, 1), "base:pipe_t0"),
        (at(3, 1), "base:pipe_t0"),
        (at(4, 1), "base:pipe_t0"),
        (at(5, 1), far),
        (at(6, 1), "base:chest"),
    ])
}

#[test]
fn the_desk_block_lists_what_can_be_supplied_and_orders_without_a_module() {
    let mut fx = line("base:route_desk_block");
    let (dust, iron) = (fx.id("copper_dust"), fx.id("iron_dust"));
    fx.conf(at(1, 1), "route:add:supply:copper_dust:10");
    fx.give(at(0, 1), dust, 14);
    fx.give(at(0, 1), iron, 5);
    fx.run(1.5);
    // 铜粉超出保留量 10 的只有 4 件；铁粉不在名单里，不列出。
    assert_eq!(fx.ind.pipes().route_catalog(at(5, 1)), [(dust, 4)]);
    fx.conf(at(5, 1), "route:order:copper_dust:4");
    fx.run(10.0);
    assert_eq!(fx.count(at(6, 1), dust), 4);
    assert_eq!(fx.count(at(0, 1), dust), 10);
}

#[test]
fn the_ledger_counts_what_moved_and_ranks_why_things_did_not() {
    let mut fx = line("base:route_node");
    let dust = fx.id("copper_dust");
    fx.conf(at(1, 1), "route:add:supply:*:0");
    fx.conf(at(5, 1), "route:add:maintain:copper_dust:8");
    fx.give(at(0, 1), dust, 8);
    fx.run(10.0);
    let (src, dst) = (
        fx.ind.pipes().route_report(at(1, 1)).unwrap(),
        fx.ind.pipes().route_report(at(5, 1)).unwrap(),
    );
    assert_eq!((src.sent, src.received), (8, 0));
    assert_eq!((dst.sent, dst.received), (0, 8));
    assert!(dst.failures.is_empty(), "供货够，没有失败");
    // 铁粉没人供：每个规划周期记一次“没有供货”。
    fx.conf(at(5, 1), "route:add:maintain:iron_dust:4");
    fx.run(3.0);
    let table = fx.ind.pipes().route_report(at(5, 1)).unwrap().failures;
    assert_eq!(table.first().map(|f| f.0), Some(Failure::NoSupply));
    assert!(table[0].1 >= 3);
}
