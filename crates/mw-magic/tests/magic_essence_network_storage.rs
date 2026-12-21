//! 谐质存储网络玩法验收：读分片，驱动 `magic_essence_network_storage` 公开接口。
//! 期望值取自登记册说明列（1,000/8,000/64,000，种类 4/8/11，供给 20 每秒），手工推导。

use mw_content::{coverage, load_shard, shard_plan, Shard};
use mw_magic::magic_essence_network_storage::*;
use mw_magic::Essence;

fn shard() -> Shard {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/magic-essence-network-storage/shard.json"
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn field(s: &Shard, id: &str, key: &str) -> String {
    let e = s.entries.iter().find(|e| e.id == id).unwrap();
    e.fields.get(key).unwrap().to_string()
}

const R: Kind = Kind::Ess(Essence::Rigid);
const H: Kind = Kind::Ess(Essence::Heat);
const F: Kind = Kind::Free;

fn amounts(list: &[(Kind, u32)]) -> Amounts {
    list.iter().copied().collect()
}

#[test]
fn shard_covers_plan_exactly() {
    let s = shard();
    let cov = coverage(&s, &shard_plan("magic-essence-network-storage").unwrap());
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
    assert_eq!(s.entries.len(), 8);
}

#[test]
fn data_matches_register_text() {
    let s = shard();
    assert_eq!(field(&s, "base:essence_cell_t1", "capacity"), "1000");
    assert_eq!(field(&s, "base:essence_cell_t1", "kinds"), "4");
    assert_eq!(field(&s, "base:essence_cell_t2", "capacity"), "8000");
    assert_eq!(field(&s, "base:essence_cell_t2", "kinds"), "8");
    assert_eq!(field(&s, "base:essence_cell_t3", "capacity"), "64000");
    assert_eq!(field(&s, "base:essence_cell_t3", "kinds"), "11");
    assert_eq!(field(&s, "base:essence_supply_port", "per_s"), "20");
    let prov: Vec<&str> = s
        .entries
        .iter()
        .filter(|e| e.provisional)
        .map(|e| e.id.as_str())
        .collect();
    assert_eq!(
        prov,
        [
            "base:essence_cell_t2",
            "base:essence_cell_t3",
            "base:essence_filter"
        ]
    );
    assert_eq!(CellTier::T1.capacity(), 1000);
    assert_eq!(CellTier::T3.max_kinds(), 11);
}

#[test]
fn cell_t1_caps_at_1000_total() {
    let mut c = Cell::new(CellTier::T1);
    assert_eq!(c.deposit(R, 900), 900);
    assert_eq!(c.deposit(H, 200), 100);
    assert_eq!(c.total(), 1000);
    assert_eq!(c.deposit(R, 1), 0);
}

#[test]
fn cell_t1_holds_four_kinds_only() {
    let mut c = Cell::new(CellTier::T1);
    let kinds = [Essence::Rigid, Essence::Flow, Essence::Heat, Essence::Decay];
    for e in kinds {
        assert_eq!(c.deposit(Kind::Ess(e), 10), 10);
    }
    assert_eq!(c.deposit(F, 10), 0, "第 5 种不收");
    assert_eq!(c.deposit(R, 5), 5, "已有的种类仍可加");
}

#[test]
fn cell_t2_takes_eight_kinds_and_t3_all_eleven() {
    let mut t2 = Cell::new(CellTier::T2);
    let mut t3 = Cell::new(CellTier::T3);
    let mut all: Vec<Kind> = Essence::ALL.into_iter().map(Kind::Ess).collect();
    all.push(F);
    assert_eq!(all.len(), 11);
    let in_t2 = all.iter().filter(|&&k| t2.deposit(k, 1) == 1).count();
    let in_t3 = all.iter().filter(|&&k| t3.deposit(k, 1) == 1).count();
    assert_eq!((in_t2, in_t3), (8, 11));
    assert_eq!(t3.deposit(R, 70_000), 64_000 - 11);
}

#[test]
fn filter_only_passes_whitelist() {
    let f = Filter::new(&[R, F]);
    assert!(f.passes(R) && f.passes(F));
    assert!(!f.passes(H));
}

fn net() -> Network {
    Network::new(vec![Cell::new(CellTier::T1), Cell::new(CellTier::T1)])
}

#[test]
fn network_spills_into_next_cell() {
    let mut n = net();
    assert_eq!(n.insert(R, 1500), 1500);
    assert_eq!(n.stock(R), 1500);
    assert_eq!(n.insert(R, 1000), 500);
    assert_eq!(n.insert(H, 1), 0, "已满");
}

#[test]
fn converter_moves_between_tank_and_network() {
    let mut n = net();
    let mut tank = 300;
    assert_eq!(tank_to_network(&mut n, R, &mut tank), 300);
    assert_eq!((tank, n.stock(R)), (0, 300));
    assert_eq!(network_to_tank(&mut n, R, 100), 100);
    assert_eq!(n.stock(R), 200);
}

#[test]
fn terminal_previews_shortfall_and_orders_whole_batch() {
    let mut n = net();
    n.insert(R, 50);
    n.insert(H, 10);
    let need = amounts(&[(R, 30), (H, 25)]);
    assert_eq!(n.shortfall(&need), amounts(&[(H, 15)]));
    assert_eq!(n.order(1, &need), Err(amounts(&[(H, 15)])));
    assert_eq!(n.reserved(R), 0, "整单失败不预留");
    n.insert(H, 15);
    assert_eq!(n.order(1, &need), Ok(()));
    assert_eq!((n.reserved(R), n.available(R)), (30, 20));
    assert_eq!(n.order(2, &amounts(&[(R, 21)])), Err(amounts(&[(R, 1)])));
}

#[test]
fn reserved_essence_cannot_be_withdrawn() {
    let mut n = net();
    n.insert(R, 50);
    n.order(1, &amounts(&[(R, 40)])).unwrap();
    assert_eq!(network_to_tank(&mut n, R, 100), 10);
    assert_eq!(n.stock(R), 40);
}

#[test]
fn supply_port_gives_twenty_per_second() {
    let mut n = net();
    n.insert(R, 100);
    n.insert(H, 100);
    n.order(7, &amounts(&[(R, 30), (H, 30)])).unwrap();
    let mut port = SupplyPort::default();
    assert_eq!(port.claim(&mut n, 7, 1000), amounts(&[(R, 20)]));
    // 第 2 秒再 20：刚还差 10，炽取 10
    assert_eq!(port.claim(&mut n, 7, 1000), amounts(&[(R, 10), (H, 10)]));
    assert_eq!(n.reserved(R), 0);
    assert_eq!(n.reserved(H), 20);
    assert_eq!(n.stock(R), 70);
}

#[test]
fn supply_port_split_steps_match_one_step() {
    let setup = || {
        let mut n = net();
        n.insert(R, 500);
        n.order(1, &amounts(&[(R, 100)])).unwrap();
        n
    };
    let (mut a, mut b) = (setup(), setup());
    let (mut pa, mut pb) = (SupplyPort::default(), SupplyPort::default());
    let one = pa.claim(&mut a, 1, 3000)[&R];
    let split: u32 = (0..60)
        .map(|_| pb.claim(&mut b, 1, 50).get(&R).copied().unwrap_or(0))
        .sum();
    assert_eq!((one, split), (60, 60));
    assert_eq!(a, b);
}

#[test]
fn supply_port_ignores_unknown_batch() {
    let mut n = net();
    n.insert(R, 10);
    assert!(SupplyPort::default().claim(&mut n, 9, 5000).is_empty());
    assert_eq!(n.stock(R), 10);
}
