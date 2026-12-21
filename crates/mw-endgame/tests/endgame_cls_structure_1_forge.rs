//! 终局结构件（一）玩法验收的恒星熔炉部分（环、舱、存档、总览屏）；解析炉部分与分片核对见同名主文件。

use mw_endgame::archive::Collector;
use mw_endgame::catalyst::Forge as CatalystForge;
use mw_endgame::endgame_cls_structure_1::*;
use mw_endgame::resolver::{Intake, Resolver, Rings, SampleKind, Yield};
use mw_endgame::star_core::{Core, Perks};
use mw_endgame::star_forge::{Bay, Forge, Recipe};
use mw_endgame::star_upgrades::{Node, Tree};
use mw_endgame::vault_tower::{Eta, Tower};

fn kind() -> SampleKind {
    SampleKind {
        item: 1,
        level: 3,
        yields: vec![Yield { item: 9, full: 1 }],
    }
}

const FULL: Intake = Intake {
    samples: 9,
    working_ml: 100_000,
    out_space_ml: 100_000,
};

#[test]
fn rings_and_sockets_limit_the_bays() {
    assert_eq!(ring_count(&[1, 2, 3]), Ok(3));
    assert_eq!(ring_count(&[1, 3]), Err(SlotError::BadRings));
    assert_eq!(ring_count(&[4]), Err(SlotError::BadRings));
    assert_eq!(fit_modules(3, 6, 6), Ok(()));
    assert_eq!(
        fit_modules(1, 3, 1),
        Err(SlotError::TooManySockets { slots: 2 })
    );
    assert_eq!(
        fit_modules(2, 4, 5),
        Err(SlotError::TooManyBays { sockets: 4 })
    );
}

#[test]
fn bay_parallel_and_thresholds() {
    let p = Perks::default();
    assert_eq!(BayKind::Smelt.parallel(3, &p, false), Ok(12));
    assert_eq!(BayKind::Molten.parallel(3, &p, false), Ok(6));
    assert_eq!(BayKind::Plasma.parallel(3, &p, false), Ok(3));
    assert_eq!(
        BayKind::Plasma.parallel(2, &p, false),
        Err(BayBlocked::NeedLevel(3))
    );
    let up = Perks {
        smelt_parallel_k: true,
        ..p
    };
    assert_eq!(BayKind::Smelt.parallel(3, &up, false), Ok(15));
    assert_eq!(
        BayKind::Final.parallel(4, &p, true),
        Err(BayBlocked::NeedLevel(5))
    );
    assert_eq!(
        BayKind::Final.parallel(5, &p, false),
        Err(BayBlocked::NeedLicense)
    );
    assert_eq!(BayKind::Final.parallel(5, &p, true), Ok(1));
    // 真实熔炉：档 2 的熔炼舱同时跑 4 × 2 = 8 批。
    let mut f = Forge::new(&[Bay::Smelt]);
    f.core.feed(1_000);
    f.core.ignite(2, &p).unwrap();
    f.order(
        0,
        20,
        Recipe {
            temp: 9_000,
            time_ms: 1_000,
        },
    );
    assert_eq!(f.chambers[0].order.as_ref().unwrap().running.len(), 8);
    assert_eq!(BayKind::Smelt.id(), "base:star_forge_smelt_bay");
}

#[test]
fn hot_ingots_only_go_to_cooling_slots() {
    assert!(route_hot_ingot(Dest::CoolingSlot));
    assert!(!route_hot_ingot(Dest::Warehouse));
}

#[test]
fn core_controller_save_keeps_level_remainder_and_nodes() {
    let mut tree = Tree::default();
    tree.buy(Node::CycleCut1, 10).unwrap();
    tree.buy(Node::CycleCut2, 10).unwrap();
    let perks = tree.perks();
    let mut core = Core::new();
    core.feed(500);
    core.ignite(3, &perks).unwrap();
    core.burn(12_345, &perks);
    let saved = save_core(&core, &tree);
    let (core2, tree2) = load_core(&saved);
    assert_eq!(core2.save(), core.save());
    assert_eq!(tree2.owned(), tree.owned());
    assert_eq!(tree2.perks(), perks);
    assert!(core2.acc() > 0);
}

#[test]
fn fuel_left_matches_the_core_running_dry() {
    let p = Perks::default();
    let mut core = Core::new();
    assert_eq!(fuel_left_ms(&core, &p), None);
    core.feed(1_100);
    core.ignite(2, &p).unwrap();
    // 点火费 100，余 1,000 份；档 2 每毫秒累加 4,000；欠第 1,001 份的毫秒是
    // ceil(1,001 × 6,000,000 / 4,000) = 1,501,500，熄火前能烧 1,501,499 毫秒。
    assert_eq!(fuel_left_ms(&core, &p), Some(1_501_499));
    assert_eq!(core.burn(2_000_000, &p), 1_501_499);
    assert!(!core.lit());
    assert_eq!(core.burned(), 1_000);
}

#[test]
fn overview_collects_the_five_readouts() {
    let p = Perks::default();
    let mut core = Core::new();
    core.feed(1_100);
    core.ignite(2, &p).unwrap();
    let mut cat = CatalystForge::new(1, 1, 7_000, 1_000_000);
    cat.residue_ml = 900;
    // 存量 500 单位，每秒输出 1,000 单位、无输入：0.5 秒耗尽。
    let tower = Tower::new(2, 500);
    let mut col = Collector::new(2);
    col.advance(100_000, true);
    let mut r = Resolver::new(Rings::new(1, 0, 0).unwrap(), 3, kind());
    assert_eq!(
        overview((&core, &p), &cat, (&tower, 0, 1_000), &col, &r).resolver_permille,
        None
    );
    r.start(&FULL).unwrap();
    r.advance(150_000, true);
    let o = overview((&core, &p), &cat, (&tower, 0, 1_000), &col, &r);
    assert_eq!(o.fuel_left_ms, Some(1_501_499));
    assert_eq!((o.catalyst_ml, o.residue_ml), (7_000, 900));
    assert_eq!(o.tower_units, 500);
    assert_eq!(o.tower_eta, Eta::EmptyIn(500));
    assert_eq!(o.particle_ms, 200_000);
    assert_eq!(o.resolver_permille, Some(250));
}
