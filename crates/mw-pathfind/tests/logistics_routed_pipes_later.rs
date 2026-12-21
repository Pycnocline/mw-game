//! 调度网后期内容组玩法验收：读分片，驱动 `logistics_routed_pipes_later` 与既有 `supply`。
//! 期望值由 Issue 说明列独立推导：模块位 2 + 最多 2 个扩位件 = 4、抽出每次 4/16/64、
//! 账本窗口 10 分钟。

use mw_pathfind::logistics_routed_pipes::Module;
use mw_pathfind::logistics_routed_pipes_later::*;
use mw_pathfind::supply::{plan_supply, Sink};
use std::collections::BTreeSet;

fn data(name: &str) -> String {
    let p = format!("{}/../mw-content/data/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(p).unwrap()
}

fn shard_ids(text: &str) -> BTreeSet<String> {
    text.split("\"id\": \"")
        .skip(1)
        .map(|s| s[..s.find('"').unwrap()].to_owned())
        .collect()
}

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

fn entry_line(text: &str, id: &str) -> String {
    text.lines()
        .find(|l| l.contains(&format!("\"id\": \"{id}\"")))
        .unwrap()
        .to_owned()
}

#[test]
fn shard_ids_equal_plan() {
    let shard = data("shards/logistics-routed-pipes-later/shard.json");
    let plan = data("shard-plan.json");
    assert_eq!(
        shard_ids(&shard),
        plan_ids(&plan, "logistics-routed-pipes-later")
    );
    assert_eq!(shard_ids(&shard).len(), 10);
    for (id, n) in [("t0", 4), ("t1", 16), ("t2", 64)] {
        let e = entry_line(&shard, &format!("base:route_mod_extract_{id}"));
        assert!(e.contains(&format!("\"per_action\": {n}")));
    }
    assert!(entry_line(&shard, "base:route_ledger")
        .contains(&format!("\"window_ms\": {LEDGER_WINDOW_MS}")));
    assert!(entry_line(&shard, "base:route_slot_kit")
        .contains(&format!("\"max_per_node\": {SLOT_KITS_MAX}")));
    assert!(data("shards/logistics-routed-pipes-later/README.md").contains("待设计"));
}

#[test]
fn slot_kits_raise_slots_to_four() {
    let mut n = WideNode::new(1);
    assert_eq!(n.slots(), 2);
    n.insert(Plug::Sweep).unwrap();
    n.insert(Plug::Sweep).unwrap();
    assert_eq!(n.insert(Plug::Sweep), Err(NodeError::SlotsFull));
    n.add_kit().unwrap();
    n.insert(Plug::Sweep).unwrap();
    n.add_kit().unwrap();
    assert_eq!(n.add_kit(), Err(NodeError::KitsFull));
    n.insert(Plug::Terminus { capacity: 10 }).unwrap();
    assert_eq!((n.slots(), n.plugs().len()), (4, 4));
    assert_eq!(n.insert(Plug::Sweep), Err(NodeError::SlotsFull));
    assert_eq!(
        n.clone().insert(Plug::Extract {
            tier: 3,
            whitelist: vec![]
        }),
        Err(NodeError::BadTier)
    );
}

#[test]
fn extract_batches_by_tier() {
    assert_eq!(
        [0, 1, 2, 3].map(extract_batch),
        [Some(4), Some(16), Some(64), None]
    );
    let contents = [(1, 100), (2, 100), (3, 100)];
    let want_all = |_: u32| 1000;
    for (tier, expect) in [(0, 4), (1, 16), (2, 64)] {
        let mut n = WideNode::new(1);
        n.insert(Plug::Extract {
            tier,
            whitelist: vec![],
        })
        .unwrap();
        assert_eq!(n.extract_plan(&contents, &want_all), vec![(1, expect)]);
    }
}

#[test]
fn extract_respects_whitelist_and_receiver_room() {
    let mut n = WideNode::new(1);
    n.insert(Plug::Extract {
        tier: 1,
        whitelist: vec![2, 3],
    })
    .unwrap();
    let contents = [(1, 50), (2, 5), (3, 50)];
    // 物品 2 只有 5 件，物品 3 的收货点只要 7 件；总批量 16。
    let plan = n.extract_plan(&contents, &|i| if i == 3 { 7 } else { 100 });
    assert_eq!(plan, vec![(2, 5), (3, 7)]);
    // 没人要就不出货。
    assert!(n.extract_plan(&contents, &|_| 0).is_empty());
}

#[test]
fn supply_module_answers_requests_but_extract_does_not() {
    let mut n = WideNode::new(9);
    n.insert(Plug::Extract {
        tier: 0,
        whitelist: vec![],
    })
    .unwrap();
    assert!(n.source(1, 100, 0, 5).is_none());
    n.insert(Plug::Core(Module::Supply {
        whitelist: vec![1],
        reserve: 10,
    }))
    .unwrap();
    let s = n.source(1, 100, 20, 5).unwrap();
    assert_eq!(plan_supply(100, &[s]), vec![(9, 70)]);
    assert!(n.source(2, 100, 0, 5).is_none());
}

#[test]
fn wide_node_sink_uses_receive_priority() {
    let mut n = WideNode::new(4);
    n.add_kit().unwrap();
    n.insert(Plug::Core(Module::Receive {
        item: Some(1),
        priority: 3,
    }))
    .unwrap();
    n.insert(Plug::Core(Module::Receive {
        item: None,
        priority: 1,
    }))
    .unwrap();
    assert_eq!(n.sink(1, 10, 2, 7).unwrap().priority, 3);
    assert_eq!(n.sink(2, 10, 2, 7).unwrap().priority, 1);
    assert!(WideNode::new(5).sink(1, 10, 0, 1).is_none());
}

#[test]
fn sweeper_cycles_kinds() {
    let mut s = Sweeper::default();
    let c = [(5, 1), (2, 3), (9, 0), (7, 2)];
    let seq: Vec<_> = (0..5).map(|_| s.next_item(&c).unwrap()).collect();
    assert_eq!(seq, vec![2, 5, 7, 2, 5]);
    assert_eq!(Sweeper::default().next_item(&[]), None);
    let sink = |id, cost, room| Sink {
        id,
        priority: 0,
        cost,
        room,
        in_flight: 0,
    };
    let sinks = [sink(1, 30, 10), sink(2, 10, 0), sink(3, 20, 10)];
    assert_eq!(nearest_sink(&sinks, 5), Some(3));
}

#[test]
fn terminus_takes_only_unwanted() {
    let mut t = Terminus::new(10);
    assert_eq!(t.accept(5, true), 0);
    assert_eq!(t.accept(8, false), 8);
    assert!(!t.is_full());
    assert_eq!(t.accept(8, false), 2);
    assert!(t.is_full());
    assert_eq!(t.stored(), 10);
    let sink = Sink {
        id: 1,
        priority: 0,
        cost: 1,
        room: 10,
        in_flight: 0,
    };
    let roomy = Terminus::new(5);
    assert_eq!(choose_dest(&[sink], Some(&roomy), 3), Some(Dest::Sink(1)));
    assert_eq!(choose_dest(&[], Some(&roomy), 3), Some(Dest::Terminus));
    assert_eq!(choose_dest(&[], Some(&roomy), 6), None);
    assert_eq!(choose_dest(&[], Some(&t), 1), None);
    assert_eq!(choose_dest(&[], None, 1), None);
}

#[test]
fn bridge_roles() {
    assert!(Bridge::new(1, 1).is_none());
    let b = Bridge::new(1, 2).unwrap();
    assert_eq!(b.role(1), Some(BridgeRole::Receiver));
    assert_eq!(b.role(2), Some(BridgeRole::Supplier));
    assert_eq!(b.role(3), None);
}

#[test]
fn remote_orderer_rules() {
    let mut r = RemoteOrderer::default();
    assert_eq!(r.order(1, true, 5, 1), Err(OrderError::NotBound));
    r.bind(40, 1);
    assert_eq!(r.order(2, true, 5, 1), Err(OrderError::OtherZone));
    assert_eq!(r.order(1, false, 5, 1), Err(OrderError::NoPermission));
    assert_eq!(r.order(1, true, 5, 0), Err(OrderError::BadOrder));
    let (desk, req) = r.order(1, true, 5, 3).unwrap();
    assert_eq!((desk, req.item, req.count), (40, 5, 3));
}

#[test]
fn desk_block_lists_searches_and_orders() {
    let mut d = DeskBlock::default();
    d.refresh(&[(3, 10), (1, 5), (3, 2), (2, 0)]);
    assert_eq!(d.list(), vec![(1, 5), (3, 12)]);
    let name = |i: u32| {
        if i == 1 {
            "Iron Plate".to_owned()
        } else {
            "Copper".to_owned()
        }
    };
    assert_eq!(d.search(&name, "plate"), vec![(1, 5)]);
    assert_eq!(d.search(&name, "").len(), 2);
    assert!(d.order(3, 12).is_some());
    assert!(d.order(2, 1).is_none());
    assert!(d.order(3, 0).is_none());
}

#[test]
fn ledger_window_and_failure_table() {
    let mut l = Ledger::default();
    l.record(0, 1, Event::Sent(10));
    l.record(100_000, 1, Event::Sent(5));
    l.record(100_000, 1, Event::Received(7));
    l.record(200_000, 2, Event::Sent(99));
    l.set_live(1, 4, 6);
    let s = l.stats(1, 300_000);
    assert_eq!((s.sent, s.received, s.in_flight, s.reserved), (15, 7, 4, 6));
    // 恰满 10 分钟的记录已出窗：0 毫秒那条在 600,000 时不再计。
    assert_eq!(l.stats(1, 599_999).sent, 15);
    assert_eq!(l.stats(1, 600_000).sent, 5);
    assert_eq!(l.stats(1, 700_000).sent, 0);
    for (t, f) in [
        (10, Failure::NoRoute),
        (20, Failure::NoReceiver),
        (30, Failure::NoReceiver),
        (40, Failure::NoSupply),
        (50, Failure::NoSupply),
        (60, Failure::NoReceiver),
    ] {
        l.record(t, 3, Event::Failed(f));
    }
    assert_eq!(
        l.failure_table(1000),
        vec![
            (Failure::NoReceiver, 3),
            (Failure::NoSupply, 2),
            (Failure::NoRoute, 1)
        ]
    );
    l.prune(600_050);
    assert_eq!(l.failure_table(600_050), vec![(Failure::NoReceiver, 1)]);
}
