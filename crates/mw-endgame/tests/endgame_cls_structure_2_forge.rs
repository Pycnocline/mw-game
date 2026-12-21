//! 终局结构件（二）玩法验收的恒星熔炉控制台与催化熔炉部分；分片核对、储能塔、致密与收集阵列见同名主文件。

use mw_endgame::catalyst::{Blocked, Forge, Mode};
use mw_endgame::endgame_cls_structure_2::{catalyst as cat, forge as fg};
use mw_endgame::star_core::{Core, Perks};
use mw_endgame::star_forge::{Bay, Forge as StarForge, Recipe};
use mw_endgame::star_upgrades::{BuyError, Node, Tree};
use serde_json::Value;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn entry(id: &str) -> Value {
    let p = format!("{ROOT}/shards/endgame-cls-structure-2/shard.json");
    let shard: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    shard["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap()
        .clone()
}

#[test]
fn ignitor_charges_100_fuel_and_the_ignite_node_takes_off_50() {
    let mut p = Perks::default();
    assert_eq!(fg::ignite_cost(&p), 100);
    assert_eq!(
        entry("base:star_forge_ignitor")["fields"]["ignite_fuel"],
        100
    );
    let mut core = Core::new();
    core.feed(150);
    core.ignite(2, &p).unwrap();
    assert_eq!(core.stock(), 50);
    // 熄火后再点火：库存 50 付不起 100 份，缺 50。
    core.burn(10_000_000, &p);
    assert!(!core.lit());
    core.feed(50);
    assert!(core.ignite(1, &p).is_err());
    p.ignite_discount = 50;
    assert_eq!(fg::ignite_cost(&p), 50);
    core.ignite(1, &p).unwrap();
    assert_eq!(core.stock(), 0);
}

#[test]
fn burn_console_shows_temp_use_and_bay_gates() {
    let p = Perks::default();
    let r = fg::burn_readout(2, &p).unwrap();
    // 核温 5,000 + 2,000 × 2；档 2 每分钟耗 40 份；等离子舱未到 3 档。
    assert_eq!((r.temp, r.fuel_per_min_milli), (9_000, 40_000));
    assert_eq!(
        r.bays,
        vec![
            (Bay::Smelt, Some(8)),
            (Bay::Melt, Some(4)),
            (Bay::Plasma, None)
        ]
    );
    let r = fg::burn_readout(5, &p).unwrap();
    assert_eq!((r.temp, r.fuel_per_min_milli), (15_000, 250_000));
    assert_eq!(r.bays[2], (Bay::Plasma, Some(5)));
    assert!(fg::burn_readout(0, &p).is_none() && fg::burn_readout(6, &p).is_none());
}

#[test]
fn upgrade_console_tracks_milestones_assigns_and_resets_when_idle() {
    let mut core = Core::new();
    core.feed(5_000);
    core.ignite(5, &Perks::default()).unwrap();
    // 档 5 每分钟 250 份：烧 12 分钟 = 3,000 份 = 3 点。
    core.burn(720_000, &Perks::default());
    let mut tree = Tree::default();
    let v = fg::upgrade_view(&core, &tree);
    assert_eq!((v.earned, v.spent, v.free()), (3, 0, 3));
    assert_eq!((v.fuel_to_next, v.batches_to_next), (1_000, 5_000));
    fg::assign(&core, &mut tree, Node::SmeltParallel).unwrap();
    assert_eq!(fg::upgrade_view(&core, &tree).free(), 0);
    assert_eq!(
        fg::assign(&core, &mut tree, Node::IgniteSaving),
        Err(BuyError::Points { missing: 1 })
    );
    let mut forge = StarForge::new(&[Bay::Smelt]);
    forge.core.feed(1_000);
    forge.core.ignite(1, &Perks::default()).unwrap();
    forge.order(
        0,
        2,
        Recipe {
            temp: 7_000,
            time_ms: 1_000,
        },
    );
    assert!(!fg::reset_if_idle(&mut tree, &forge));
    assert!(tree.has(Node::SmeltParallel));
    forge.advance(2_000);
    assert!(fg::all_idle(&forge));
    assert!(fg::reset_if_idle(&mut tree, &forge));
    assert!(tree.owned().is_empty());
}

#[test]
fn converge_array_unlocks_600_ml_batches_and_doubles_parallel() {
    let mut f = Forge::new(1, 1, 100_000, 1_000_000);
    assert!(!cat::lock_mode(&mut f, Mode::Converge, false));
    assert_eq!(f.mode, Mode::Normal);
    assert!(cat::lock_mode(&mut f, Mode::Converge, true));
    assert_eq!(f.cap(), 2);
    f.waiting = 4;
    f.advance(0);
    // 汇聚 600 毫升一批，并行 1 × 2 = 2 批同时开工。
    assert_eq!(f.in_flight(), 2);
    assert_eq!(f.catalyst_ml, 100_000 - 1_200);
    assert!(
        !cat::lock_mode(&mut f, Mode::Normal, true),
        "在制时不能换模式"
    );
    let e = entry("base:catalyst_converge_array")["fields"].clone();
    assert_eq!(
        (
            e["catalyst_ml_per_batch"].as_u64(),
            e["power_multiplier"].as_u64()
        ),
        (Some(600), Some(2))
    );
}

#[test]
fn coil_tier_caps_the_catalyst_tier() {
    assert!(cat::coil_allows(6, 6) && !cat::coil_allows(6, 7));
    assert!(cat::coil_allows(7, 7) && !cat::coil_allows(5, 4));
}

#[test]
fn regenerator_restores_100_ml_per_second_one_to_one() {
    assert_eq!(cat::regen_capacity_ml(1, 1_000), 100);
    assert_eq!(cat::regen_capacity_ml(3, 2_500), 750);
    let mut f = Forge::new(1, 1, 1_000, 1_000_000);
    f.waiting = 1;
    f.advance(20_000);
    // 完工得残液 900，再生槽 9 秒还原完，催化液回到 900。
    assert_eq!((f.catalyst_ml, f.residue_ml), (0, 900));
    f.advance(9_000);
    assert_eq!((f.catalyst_ml, f.residue_ml), (900, 0));
    assert_eq!(cat::REGEN_ML_PER_S, 100);
}

#[test]
fn preview_panel_lists_cost_return_loss_and_regen_load() {
    let f = Forge::new(1, 1, 10_000, 1_000_000);
    let p = cat::panel(&f, 3);
    // 每批 1,000 毫升、返还 900、净损耗 100；每 20 秒产 900 即 45 毫升/秒，一台再生槽 100 毫升/秒。
    assert_eq!((p.cost_ml, p.residue_ml, p.net_loss_ml), (1_000, 900, 100));
    assert_eq!(p.regen_load_permille, Some(450));
    assert!(p.preview.waits.is_empty());
    assert_eq!(p.preview.finish_ms, 60_000);
    let mut g = Forge::new(2, 1, 10_000, 1_000_000);
    g.converge_array = true;
    assert!(g.set_mode(Mode::Converge));
    // 汇聚并行 4 批，每批残液 570 毫升：4 × 570 ÷ 20 秒 = 114 毫升/秒，超过一台再生槽。
    assert_eq!(cat::panel(&g, 4).regen_load_permille, Some(1_140));
    assert_eq!(
        cat::panel(&Forge::new(1, 0, 0, 0), 1).regen_load_permille,
        None
    );
}

#[test]
fn drain_valve_unblocks_a_full_residue_tank_without_destroying() {
    let mut f = Forge::new(1, 0, 10_000, 1_000);
    f.residue_ml = 800;
    assert_eq!(f.blocked(), Some(Blocked::ResidueSpace { missing_ml: 700 }));
    assert_eq!(cat::drain_residue(&mut f, 500, false), 0);
    // 罐容 1,000、开一批要空 900：残液 800 时缺 700；放出 500 后仍缺 200，再放空一罐才通。
    let first = cat::drain_residue(&mut f, 500, true);
    assert_eq!((first, f.residue_ml), (500, 300));
    assert_eq!(f.blocked(), Some(Blocked::ResidueSpace { missing_ml: 200 }));
    let second = cat::drain_residue(&mut f, 500, true);
    assert_eq!((second, f.residue_ml), (300, 0));
    assert_eq!(f.blocked(), None);
    assert_eq!(first + second + f.residue_ml, 800);
}
