//! 恒星熔炉升级节点验收：读分片、驱动升级树与核心。期望值由登记册说明列与设计篇手工推导。

use mw_endgame::endgame_cls_upgrade::*;
use mw_endgame::star_core::{Core, Perks};
use mw_endgame::star_forge::{Bay, Forge, Recipe};
use mw_endgame::star_upgrades::{Branch, BuyError, Node, Tree, ALL};
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");
const GROUP: &str = "endgame-cls-upgrade";

fn shard() -> Value {
    let p = format!("{ROOT}/shards/{GROUP}/shard.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap()
        .clone()
}

fn tree(ids: &[&str]) -> Tree {
    tree_from_ids(ids, true, 100).unwrap()
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan[GROUP]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let have: BTreeSet<String> = shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(have, want);
    assert_eq!(want.len(), 12);
    let coded: BTreeSet<String> = ALL.iter().map(|&n| node_id(n).to_owned()).collect();
    assert_eq!(coded, want);
    for &n in &ALL {
        assert_eq!(node_from_id(node_id(n)), Some(n));
    }
    assert_eq!(node_from_id("base:nope"), None);
}

#[test]
fn costs_in_data_equal_the_description_column() {
    let want = [
        ("smelt_parallel", 3),
        ("molten_parallel", 3),
        ("plasma_parallel", 4),
        ("fuel_saving_1", 2),
        ("fuel_saving_2", 3),
        ("heat_boost", 3),
        ("cycle_cut_1", 2),
        ("cycle_cut_2", 3),
        ("ignite_saving", 1),
        ("mark_boost", 4),
        ("heat_recycle", 2),
        ("final_license", 5),
    ];
    let mut sum = 0;
    for (k, c) in want {
        let e = entry(&format!("base:star_forge_up_{k}"));
        assert_eq!(e["fields"]["cost_points"], c, "{k}");
        assert_eq!(e["provisional"], false);
        sum += c;
    }
    assert_eq!(sum, TOTAL_POINTS);
    assert_eq!(ALL.iter().map(|n| n.cost()).sum::<u64>(), TOTAL_POINTS);
}

#[test]
fn plasma_parallel_adds_one_bay_slot() {
    let t = tree(&["base:star_forge_up_plasma_parallel"]);
    let mut f = Forge::new(&[Bay::Plasma]);
    f.perks = t.perks();
    f.core.feed(1_000);
    f.core.ignite(3, &f.perks).unwrap();
    // 档 3 的等离子舱并行 3，加 1 为 4；核温 11,000 够配方温度 11,000。
    assert!(f.order(
        0,
        10,
        Recipe {
            temp: 11_000,
            time_ms: 1_000
        }
    ));
    assert_eq!(f.chambers[0].order.as_ref().unwrap().running.len(), 4);
    assert_eq!(effect(Node::PlasmaParallel), Effect::PlasmaParallelPlus(1));
    // 没建等离子舱买不了。
    assert_eq!(
        tree_from_ids(&["base:star_forge_up_plasma_parallel"], false, 100),
        Err(LoadError::Buy(
            Node::PlasmaParallel,
            BuyError::NeedPlasmaBay
        ))
    );
}

#[test]
fn fuel_saving_cuts_five_percent_per_level_of_the_per_minute_burn() {
    let burned_in_a_minute = |ids: &[&str]| {
        let perks = tree(ids).perks();
        let mut core = Core::new();
        core.feed(1_000);
        core.ignite(2, &perks).unwrap();
        core.burn(60_000, &perks);
        core.burned()
    };
    // 档 2 每分钟 40 份；−5% 为 38，再 −5% 共 −10% 为 36。
    assert_eq!(burned_in_a_minute(&[]), 40);
    assert_eq!(
        burned_in_a_minute(&["base:star_forge_up_fuel_saving_1"]),
        38
    );
    assert_eq!(
        burned_in_a_minute(&[
            "base:star_forge_up_fuel_saving_1",
            "base:star_forge_up_fuel_saving_2"
        ]),
        36
    );
    assert_eq!(effect(Node::FuelSaving2), Effect::FuelSaving(5));
}

#[test]
fn second_saving_node_needs_the_first() {
    assert_eq!(
        tree_from_ids(&["base:star_forge_up_fuel_saving_2"], true, 100),
        Err(LoadError::Buy(
            Node::FuelSaving2,
            BuyError::NeedNode(Node::FuelSaving1)
        ))
    );
    assert_eq!(prerequisites(Node::FuelSaving2), &[Node::FuelSaving1]);
    assert_eq!(prerequisites(Node::CycleCut2), &[Node::CycleCut1]);
}

#[test]
fn parallel_nodes_add_k() {
    let p = tree(&[
        "base:star_forge_up_smelt_parallel",
        "base:star_forge_up_molten_parallel",
    ])
    .perks();
    // 档 3：熔炼 4 × 3 + 3 = 15，熔融 2 × 3 + 3 = 9。
    assert_eq!(Bay::Smelt.parallel(3, &p), 15);
    assert_eq!(Bay::Melt.parallel(3, &p), 9);
}

#[test]
fn heat_boost_and_cycle_cuts() {
    let p = tree(&[
        "base:star_forge_up_heat_boost",
        "base:star_forge_up_cycle_cut_1",
        "base:star_forge_up_cycle_cut_2",
    ])
    .perks();
    let mut core = Core::new();
    core.feed(1_000);
    assert_eq!(core.temp(&p), 0);
    core.ignite(1, &p).unwrap();
    assert_eq!(core.temp(&p), 5_000 + 2_000 + 500);
    // 批时长 −10% 再 −10%：1,000 毫秒的批变 800 毫秒。
    let mut f = Forge::new(&[Bay::Smelt]);
    f.perks = p;
    f.core = core;
    f.order(
        0,
        1,
        Recipe {
            temp: 7_000,
            time_ms: 1_000,
        },
    );
    assert_eq!(f.chambers[0].order.as_ref().unwrap().running, vec![800]);
}

#[test]
fn ignite_saving_and_mark_boost() {
    let p = tree(&["base:star_forge_up_ignite_saving"]).perks();
    let mut core = Core::new();
    core.feed(50);
    core.ignite(1, &p).unwrap();
    assert_eq!(core.stock(), 0);
    // 里程碑加速需要节约分支已分配 3 点：点火优化 1 点不够，加燃料节约一共 3 点才行。
    assert_eq!(
        tree_from_ids(
            &[
                "base:star_forge_up_ignite_saving",
                "base:star_forge_up_mark_boost"
            ],
            true,
            100
        ),
        Err(LoadError::Buy(
            Node::MarkBoost,
            BuyError::NeedBranchPoints(3)
        ))
    );
    assert_eq!(
        other_requirement(Node::MarkBoost),
        Some(Other::BranchPoints(Branch::Saving, 3))
    );
    let p = tree(&[
        "base:star_forge_up_ignite_saving",
        "base:star_forge_up_fuel_saving_1",
        "base:star_forge_up_mark_boost",
    ])
    .perks();
    let mut core = Core::new();
    core.feed(2_000);
    core.ignite(5, &p).unwrap();
    // 档 5 每分钟 250 份 ×（1 − 5%）= 237.5：约 3.4 分钟烧满 800 份，此前不到 800 没有点数。
    core.burn(180_000, &p);
    assert_eq!(core.burned(), 712);
    assert_eq!(core.points_earned(&p), 0);
    core.burn(30_000, &p);
    assert_eq!(core.burned(), 831);
    assert_eq!(core.points_earned(&p), 1);
}

#[test]
fn final_license_needs_heat_boost_and_plasma_parallel() {
    let err = tree_from_ids(&["base:star_forge_up_final_license"], true, 100);
    assert_eq!(
        err,
        Err(LoadError::Buy(
            Node::FinalLicense,
            BuyError::NeedNode(Node::HeatBoost)
        ))
    );
    let err = tree_from_ids(
        &[
            "base:star_forge_up_heat_boost",
            "base:star_forge_up_final_license",
        ],
        true,
        100,
    );
    assert_eq!(
        err,
        Err(LoadError::Buy(
            Node::FinalLicense,
            BuyError::NeedNode(Node::PlasmaParallel)
        ))
    );
    let t = tree(&[
        "base:star_forge_up_heat_boost",
        "base:star_forge_up_plasma_parallel",
        "base:star_forge_up_final_license",
    ]);
    assert!(t.final_license());
    assert_eq!(t.spent(), 3 + 4 + 5);
    assert_eq!(Perks::default(), Tree::default().perks());
    assert_eq!(
        tree_from_ids(&["base:unknown"], true, 1),
        Err(LoadError::UnknownId("base:unknown".into()))
    );
}
