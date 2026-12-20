//! 抽送节点内容组玩法验收：读分片，驱动 `logistics_transfer_nodes`。
//! 期望值按 Issue 说明列手工推导：白名单 9 项、每 1,000 毫秒一包（4 件）、提速件每个 250 毫秒最多 3 个。

use mw_logistics::logistics_transfer_nodes::*;
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::{Blocked, Stack};
use std::collections::BTreeSet;

fn data(name: &str) -> String {
    let p = format!("{}/../mw-content/data/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(p).unwrap()
}

/// 不引入 JSON 依赖：分片里每个条目标识都写成 `"id": "..."`。
fn shard_ids(text: &str) -> BTreeSet<String> {
    text.split("\"id\": \"")
        .skip(1)
        .map(|s| s[..s.find('"').unwrap()].to_owned())
        .collect()
}

/// 预期清单里 `"<组>": [ ... ]` 数组内的全部字符串。
fn plan_ids(text: &str, group: &str) -> BTreeSet<String> {
    let rest = &text[text.find(&format!("\"{group}\": [")).unwrap()..];
    let body = &rest[rest.find('[').unwrap() + 1..];
    body[..body.find(']').unwrap()]
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// 取某条目到下一个条目之间的文本，用于核对字段。
fn entry_text(text: &str, id: &str) -> String {
    let rest = &text[text.find(&format!("\"id\": \"{id}\"")).unwrap()..];
    let end = rest[1..].find("\"id\": ").map_or(rest.len(), |n| n + 1);
    rest[..end].to_owned()
}

#[test]
fn shard_ids_equal_plan() {
    let shard = shard_ids(&data("shards/logistics-transfer-nodes/shard.json"));
    let plan = plan_ids(&data("shard-plan.json"), "logistics-transfer-nodes");
    assert_eq!(shard, plan);
    assert_eq!(shard.len(), 6);
    assert!(std::path::Path::new(&format!(
        "{}/../mw-content/data/shards/logistics-transfer-nodes/README.md",
        env!("CARGO_MANIFEST_DIR")
    ))
    .is_file());
}

#[test]
fn shard_records_description_numbers() {
    let t = data("shards/logistics-transfer-nodes/shard.json");
    assert!(entry_text(&t, "base:pipe_filter").contains("\"whitelist_max\": 9"));
    assert!(entry_text(&t, "base:transfer_node").contains("\"interval_ms\": 1000"));
    let kit = entry_text(&t, "base:transfer_boost_kit");
    assert!(kit.contains("\"step_ms\": 250") && kit.contains("\"max_per_node\": 3"));
}

#[test]
fn filter_takes_nine_and_passes_only_listed() {
    let nine: Vec<u32> = (1..=9).collect();
    let mut f = PipeFilter::new(&nine).unwrap();
    assert_eq!(f.len(), 9);
    assert!(f.passes(5) && !f.passes(10) && !f.passes(0));
    assert_eq!(f.add(10), Err(FilterFull));
    assert_eq!(f.add(3), Ok(()), "listed item again changes nothing");
    assert!(PipeFilter::new(&(1..=10).collect::<Vec<_>>()).is_err());
    assert!(
        !PipeFilter::default().passes(1),
        "empty list passes nothing"
    );
}

#[test]
fn limiter_keeps_at_most_cap_of_each_kind() {
    let l = Limiter { cap: 10 };
    assert_eq!(l.admit(7, 4), 3);
    assert_eq!(l.admit(0, 4), 4);
    assert_eq!(l.admit(10, 4), 0);
    assert_eq!(l.admit(12, 4), 0);
    let mut chest = Chest::new(4, 64);
    chest.give(Stack { item: 1, count: 8 });
    assert_eq!(l.admit_into(&chest, Stack { item: 1, count: 4 }), 2);
    assert_eq!(l.admit_into(&chest, Stack { item: 2, count: 4 }), 4);
}

#[test]
fn boost_kits_shorten_by_250_down_to_250() {
    assert_eq!(
        [0, 1, 2, 3, 4].map(interval_ms),
        [1_000, 750, 500, 250, 250]
    );
    let mut n = TransferNode::new(0);
    assert!(n.add_kit() && n.add_kit() && n.add_kit());
    assert!(!n.add_kit(), "a fourth kit is refused");
    assert_eq!(n.probe().interval_ms, 250);
}

/// 单目的地推进：每次现建借用，便于中途读箱子。
fn step(n: &mut TransferNode, id: u32, t: u64, src: &mut Chest, a: &mut Chest) -> Vec<Moved> {
    n.advance(t, src, &mut [(id, a as &mut dyn ItemStore)])
}

fn source() -> Chest {
    let mut c = Chest::new(2, 64);
    c.give(Stack { item: 1, count: 20 });
    c
}

#[test]
fn node_pulls_one_packet_per_second() {
    let (mut src, mut a) = (source(), Chest::new(4, 64));
    let mut n = TransferNode::new(0);
    n.add_destination(7);
    assert!(step(&mut n, 7, 999, &mut src, &mut a).is_empty());
    let m = step(&mut n, 7, 1_000, &mut src, &mut a);
    assert_eq!(m.len(), 1);
    assert_eq!((m[0].at_ms, m[0].dest, m[0].stack.count), (1_000, 7, 4));
    assert_eq!(step(&mut n, 7, 3_000, &mut src, &mut a).len(), 2);
    assert_eq!(a.total(), 12);
    assert_eq!(src.total(), 8);
}

#[test]
fn full_boost_pulls_every_250_ms() {
    let (mut src, mut a) = (source(), Chest::new(4, 64));
    let mut n = TransferNode::new(0);
    n.add_destination(1);
    for _ in 0..3 {
        n.add_kit();
    }
    // 第一次拉取在起点后一个基础间隔；之后每 250 毫秒一次。
    step(&mut n, 1, 1_000, &mut src, &mut a);
    assert_eq!(a.total(), 4);
    step(&mut n, 1, 2_000, &mut src, &mut a);
    assert_eq!(a.total(), 4 + 16);
}

#[test]
fn slicing_time_gives_the_same_result() {
    let run = |dt: u64| {
        let (mut src, mut a) = (source(), Chest::new(4, 64));
        let mut n = TransferNode::new(0);
        n.add_destination(1);
        let mut t = 0;
        while t < 4_000 {
            t += dt;
            step(&mut n, 1, t, &mut src, &mut a);
        }
        (a.total(), src.total())
    };
    assert_eq!(run(1), run(4_000));
    assert_eq!(run(1), (16, 4));
}

#[test]
fn destinations_fill_in_list_order_and_overflow_goes_on() {
    let mut src = source();
    let (mut a, mut b) = (Chest::new(1, 6), Chest::new(4, 64));
    let mut n = TransferNode::new(0);
    n.add_destination(1);
    n.add_destination(2);
    n.add_destination(1);
    assert_eq!(n.probe().destinations, vec![1, 2]);
    n.advance(2_000, &mut src, &mut [(2, &mut b), (1, &mut a)]);
    // A 只容 6 件：第一包 4 件，第二包 2 件进 A、2 件进 B。
    assert_eq!((a.total(), b.total()), (6, 2));
    n.move_destination(2, 0);
    assert_eq!(n.probe().destinations, vec![2, 1]);
    n.remove_destination(1);
    assert_eq!(n.probe().destinations, vec![2]);
}

#[test]
fn blocked_reasons_and_no_loss() {
    let mut src = Chest::new(1, 64);
    let mut a = Chest::new(1, 64);
    let mut n = TransferNode::new(0);
    n.add_destination(1);
    step(&mut n, 1, 1_000, &mut src, &mut a);
    assert_eq!(n.probe().waiting, Some(Blocked::SourceEmpty));
    a.give(Stack { item: 2, count: 64 });
    src.give(Stack { item: 1, count: 4 });
    step(&mut n, 1, 2_000, &mut src, &mut a);
    assert_eq!(n.probe().waiting, Some(Blocked::ReceiverFull));
    assert_eq!(src.total(), 4, "refused cargo goes back to the source");
}
