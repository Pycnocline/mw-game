//! 谐质存储网络（后续批）玩法验收：读分片，驱动公开接口。期望值由登记册说明列手工推导。

use mw_content::{coverage, load_shard, shard_plan, Shard};
use mw_magic::magic_essence_network_storage::{Amounts, Cell, CellTier, Kind, Network};
use mw_magic::magic_essence_network_storage_later::*;
use mw_magic::Essence;
use std::collections::BTreeMap;

fn shard() -> Shard {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/magic-essence-network-storage-later/shard.json"
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn field(id: &str, key: &str) -> serde_json::Value {
    let s = shard();
    let e = s.entries.iter().find(|e| e.id == id).unwrap();
    assert!(e.provisional);
    e.fields[key].clone()
}

const RIGID: Kind = Kind::Ess(Essence::Rigid);
const FLOW: Kind = Kind::Ess(Essence::Flow);

fn net() -> Network {
    Network::new(vec![Cell::new(CellTier::T1)])
}

#[test]
fn shard_covers_plan_exactly() {
    let s = shard();
    let cov = coverage(
        &s,
        &shard_plan("magic-essence-network-storage-later").unwrap(),
    );
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
    assert_eq!(s.entries.len(), 6);
}

#[test]
fn pump_pushes_20_per_second_and_respects_segment_and_full() {
    assert_eq!(field("base:essence_pump", "rate_per_s"), 20);
    let mut p = Pump::default();
    // 1 秒：源 100、目标空位 100、段限额 100，只推 20。
    assert_eq!(p.push(1_000, 100, 100, 100), 20);
    // 段限额 5 更紧：只推 5；目标满则为 0。
    assert_eq!(p.push(1_000, 100, 100, 5), 5);
    assert_eq!(p.push(1_000, 100, 0, 100), 0);
    // 100 毫秒一步，10 步共 20 谐，与一次 1 秒相同。
    let mut q = Pump::default();
    let total: u32 = (0..10).map(|_| q.push(100, 100, 100, 100)).sum();
    assert_eq!(total, 20);
}

#[test]
fn import_port_filters_keeps_reserve_and_limits_rate() {
    assert_eq!(field("base:essence_import_port", "rate_per_s"), 20);
    let mut n = net();
    let mut port = ImportPort::new(&[RIGID]);
    port.set_keep(RIGID, 90);
    let mut tank = 100;
    // 罐 100、保留 90：只有 10 可抽，1 秒上限 20，故抽 10。
    assert_eq!(port.step(&mut n, RIGID, &mut tank, 1_000), 10);
    assert_eq!((tank, n.stock(RIGID)), (90, 10));
    assert_eq!(
        port.step(&mut n, RIGID, &mut tank, 1_000),
        0,
        "到保留量为止"
    );
    // 不在白名单的种类不抽。
    let mut other = 50;
    assert_eq!(port.step(&mut n, FLOW, &mut other, 1_000), 0);
    // 无保留、罐 100：1 秒只抽 20。
    let mut free = ImportPort::new(&[FLOW]);
    let mut t2 = 100;
    assert_eq!(free.step(&mut n, FLOW, &mut t2, 1_000), 20);
    assert_eq!(t2, 80);
}

#[test]
fn export_port_fills_tank_to_target_at_20_per_second() {
    assert_eq!(field("base:essence_export_port", "rate_per_s"), 20);
    let mut n = net();
    n.insert(RIGID, 100);
    let mut port = ExportPort::default();
    let mut tank = 0;
    // 目标 30：第 1 秒放 20，第 2 秒只放 10，之后不再放。
    assert_eq!(port.step(&mut n, RIGID, &mut tank, 30, 1_000, 1_000), 20);
    assert_eq!(port.step(&mut n, RIGID, &mut tank, 30, 1_000, 1_000), 10);
    assert_eq!(port.step(&mut n, RIGID, &mut tank, 30, 1_000, 1_000), 0);
    assert_eq!((tank, n.stock(RIGID)), (30, 70));
    // 罐容量 25 压过目标 30。
    let mut t = 0;
    let mut port2 = ExportPort::default();
    port2.step(&mut n, RIGID, &mut t, 30, 25, 5_000);
    // 5 秒额度 100，空位 min(30, 25) = 25，故放 25。
    assert_eq!(t, 25);
}

#[test]
fn extract_pattern_orders_scrap_for_missing_essence() {
    let pat = ExtractPattern {
        item: "base:scrap".into(),
        yields: Amounts::from([(RIGID, 3)]),
    };
    let miss = Amounts::from([(RIGID, 10)]);
    let scrap = BTreeMap::from([("base:scrap".to_string(), 10)]);
    // 缺 10、每件析 3：向上取整 4 件。
    let (orders, still) = plan_extract(&miss, std::slice::from_ref(&pat), &scrap);
    assert_eq!(orders, vec![("base:scrap".to_string(), 4)]);
    assert!(still.is_empty());
    // 库存只有 2 件：全用，析出 6，仍缺 4。
    let few = BTreeMap::from([("base:scrap".to_string(), 2)]);
    let (orders, still) = plan_extract(&miss, std::slice::from_ref(&pat), &few);
    assert_eq!(orders, vec![("base:scrap".to_string(), 2)]);
    assert_eq!(still, Amounts::from([(RIGID, 4)]));
    // 样板不产出的种类：不下单、仍缺。
    let (orders, still) = plan_extract(&Amounts::from([(FLOW, 1)]), &[pat], &scrap);
    assert!(orders.is_empty());
    assert_eq!(still, Amounts::from([(FLOW, 1)]));
}

#[test]
fn portable_terminal_works_within_64_blocks_free_of_energy() {
    assert_eq!(field("base:essence_terminal_portable", "range_blocks"), 64);
    assert_eq!(TERMINAL_ENERGY, 0);
    assert!(PortableTerminal::in_range(64, 0, 0));
    assert!(PortableTerminal::in_range(36, 36, 36), "距离约 62.4");
    assert!(!PortableTerminal::in_range(37, 37, 37), "距离约 64.1");
    assert!(!PortableTerminal::in_range(65, 0, 0));
    let t = PortableTerminal;
    let mut n = net();
    n.insert(RIGID, 50);
    let need = Amounts::from([(RIGID, 80)]);
    assert_eq!(t.stock(&n, RIGID, true), Some(50));
    assert_eq!(t.stock(&n, RIGID, false), None);
    assert_eq!(
        t.preview(&n, &need, true),
        Some(Amounts::from([(RIGID, 30)]))
    );
    assert_eq!(t.order(&mut n, 1, &need, false), None);
    assert_eq!(
        t.order(&mut n, 1, &need, true),
        Some(Err(Amounts::from([(RIGID, 30)])))
    );
    let ok = Amounts::from([(RIGID, 50)]);
    assert_eq!(t.order(&mut n, 1, &ok, true), Some(Ok(())));
    assert_eq!(n.reserved(RIGID), 50);
}

#[test]
fn auto_bench_pauses_with_shortfall_then_resumes() {
    let bench = AutoBench::new(Amounts::from([(RIGID, 20), (FLOW, 5)]));
    let mut n = net();
    n.insert(RIGID, 20);
    // 缺 5 流：暂停并说明，不预留任何谐质。
    assert_eq!(
        bench.try_batch(&mut n, 1),
        BenchState::Paused(Amounts::from([(FLOW, 5)]))
    );
    assert_eq!(n.reserved(RIGID), 0);
    // 补齐后恢复，整批预留。
    n.insert(FLOW, 5);
    assert_eq!(bench.try_batch(&mut n, 1), BenchState::Ready);
    assert_eq!((n.reserved(RIGID), n.reserved(FLOW)), (20, 5));
}
