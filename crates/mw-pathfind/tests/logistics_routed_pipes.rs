//! 调度节点内容组玩法验收：读分片，驱动 `logistics_routed_pipes` 与既有 `supply` 选源选宿。
//! 期望值按 Issue 说明列手工推导：最多 2 个模块、扣除在途量后才补请求。

use mw_pathfind::logistics_routed_pipes::*;
use mw_pathfind::supply::{choose_sink, plan_supply};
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
    let shard = shard_ids(&data("shards/logistics-routed-pipes/shard.json"));
    let plan = plan_ids(&data("shard-plan.json"), "logistics-routed-pipes");
    assert_eq!(shard, plan);
    assert_eq!(shard.len(), 6);
    assert!(std::path::Path::new(&format!(
        "{}/../mw-content/data/shards/logistics-routed-pipes/README.md",
        env!("CARGO_MANIFEST_DIR")
    ))
    .is_file());
}

#[test]
fn shard_records_description_numbers() {
    let t = data("shards/logistics-routed-pipes/shard.json");
    assert!(entry_text(&t, "base:route_node").contains("\"module_slots\": 2"));
    assert!(entry_text(&t, "base:route_mod_maintain").contains("\"subtract_in_flight\": true"));
}

#[test]
fn node_takes_two_modules_and_refuses_a_third() {
    let mut n = RouteNode::new(1);
    assert_eq!(n.insert(Module::Desk), Ok(()));
    assert_eq!(
        n.insert(Module::Receive {
            item: None,
            priority: 1
        }),
        Ok(())
    );
    assert_eq!(n.insert(Module::Desk), Err(SlotsFull));
    assert_eq!(n.modules().len(), 2);
}

#[test]
fn receive_named_or_any_with_priority() {
    let mut n = RouteNode::new(1);
    n.insert(Module::Receive {
        item: Some(5),
        priority: 9,
    })
    .unwrap();
    n.insert(Module::Receive {
        item: None,
        priority: 2,
    })
    .unwrap();
    assert_eq!(n.receive_priority(5), Some(9));
    assert_eq!(n.receive_priority(6), Some(2));
    let only = {
        let mut m = RouteNode::new(2);
        m.insert(Module::Receive {
            item: Some(5),
            priority: 1,
        })
        .unwrap();
        m
    };
    assert_eq!(only.receive_priority(6), None);
    assert!(only.sink(6, 10, 0, 0).is_none());
}

#[test]
fn higher_priority_sink_wins_and_in_flight_uses_up_room() {
    let mk = |id, priority| {
        let mut n = RouteNode::new(id);
        n.insert(Module::Receive {
            item: None,
            priority,
        })
        .unwrap();
        n
    };
    let (a, b) = (mk(1, 1), mk(2, 5));
    // 高优先级的 2 号房间 10、在途 8，只剩 2，放不下 4 件。
    let sinks = [a.sink(7, 10, 0, 3).unwrap(), b.sink(7, 10, 8, 1).unwrap()];
    assert_eq!(choose_sink(&sinks, 4), Some(1));
    assert_eq!(choose_sink(&sinks, 2), Some(2));
}

#[test]
fn supply_keeps_reserve_and_committed_and_respects_whitelist() {
    let mut n = RouteNode::new(3);
    n.insert(Module::Supply {
        whitelist: vec![4],
        reserve: 20,
    })
    .unwrap();
    assert!(n.source(9, 100, 0, 1).is_none(), "not on the whitelist");
    let s = n.source(4, 50, 10, 1).unwrap();
    // 50 − 20 保留 − 10 已承诺 = 20 可供。
    assert_eq!(plan_supply(100, &[s]), vec![(3, 20)]);
    let s = n.source(4, 80, 10, 1).unwrap();
    assert_eq!(plan_supply(100, &[s]), vec![(3, 50)]);
}

#[test]
fn supply_without_whitelist_offers_everything() {
    let mut n = RouteNode::new(3);
    n.insert(Module::Supply {
        whitelist: vec![],
        reserve: 0,
    })
    .unwrap();
    assert!(n.source(1, 5, 0, 0).is_some() && n.source(2, 5, 0, 0).is_some());
}

#[test]
fn requests_fill_from_cheapest_source_first() {
    let mk = |id, have| {
        let mut n = RouteNode::new(id);
        n.insert(Module::Supply {
            whitelist: vec![],
            reserve: 0,
        })
        .unwrap();
        n.source(4, have, 0, u64::from(id) * 10).unwrap()
    };
    // 需要 25：近的 1 号只有 10，剩下的 15 来自 2 号。
    assert_eq!(
        plan_supply(25, &[mk(2, 40), mk(1, 10)]),
        vec![(1, 10), (2, 15)]
    );
}

#[test]
fn maintain_requests_only_the_shortfall_after_in_flight() {
    let mut n = RouteNode::new(1);
    n.insert(Module::Maintain {
        item: 4,
        target: 100,
    })
    .unwrap();
    let ask = |have: u32, fly: u32| n.maintain_requests(&|_| have, &|_| fly);
    assert_eq!(ask(30, 25), vec![Request { item: 4, count: 45 }]);
    assert_eq!(ask(30, 70), vec![]);
    assert_eq!(ask(100, 0), vec![]);
    assert_eq!(
        ask(0, 0),
        vec![Request {
            item: 4,
            count: 100
        }]
    );
}

#[test]
fn desk_orders_need_a_desk_and_a_count() {
    let mut n = RouteNode::new(1);
    assert!(n.desk_order(4, 10).is_none());
    n.insert(Module::Desk).unwrap();
    assert_eq!(n.desk_order(4, 10), Some(Request { item: 4, count: 10 }));
    assert_eq!(n.desk_order(4, 0), None);
}
