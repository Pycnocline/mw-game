//! 小型发生器站点：存料、按用掉的能量点燃、存读档、冷热与谐质。

use mw_magic::magic_flower_mana_network::ItemBurner;
use mw_mod_magic::{FlowerGenerator, GeneratorKind};
use mw_runtime::sites::power_link::Generates;
use mw_runtime::sites::supply_link::Needs;
use mw_runtime::sites::world_link::{Stocked, WorldRequests};
use mw_runtime::sites::Site;

fn burner(kind: &str) -> FlowerGenerator {
    FlowerGenerator::place(&[kind]).expect("放得下")
}

fn edit(g: &mut FlowerGenerator, op: &str, args: &[&str]) -> Result<(), String> {
    g.edit(op, args).map(drop)
}

#[test]
fn burns_whole_items_as_energy_is_used() {
    let mut g = burner("chaff");
    edit(&mut g, "store", &["straw", "3"]).unwrap();
    assert_eq!(g.view().offer_mu(), 60_000);
    assert!(
        edit(&mut g, "store", &["bran", "1"]).is_err(),
        "一次只放一种"
    );
    edit(&mut g, "burned", &["1000"]).unwrap();
    let v = g.view();
    assert_eq!((v.fuel.unwrap().1, v.reserve_mu), (2, 19_000));
    assert_eq!(g.view().offer_mu(), 59_000);
    assert!(edit(&mut g, "burned", &["59001"]).is_err());
    edit(&mut g, "burned", &["59000"]).unwrap();
    assert_eq!((g.view().offer_mu(), g.view().fuel), (0, None));
}

#[test]
fn matches_the_rule_burner_over_many_small_draws() {
    let mut rule = ItemBurner::chaff(5);
    let mut g = burner("chaff");
    edit(&mut g, "store", &["straw", "5"]).unwrap();
    let mut drawn = 0;
    for _ in 0..137 {
        let got = rule.draw(20, 50);
        drawn += got;
        if got > 0 {
            edit(&mut g, "burned", &[&got.to_string()]).unwrap();
        }
    }
    assert_eq!(g.view().offer_mu(), 100_000 - drawn);
    assert_eq!(g.view().fuel.map_or(0, |f| u64::from(f.1)), rule.items);
}

#[test]
fn keeps_fuel_and_reserve_through_save() {
    let mut g = burner("leaf");
    edit(&mut g, "store", &["sapling", "7"]).unwrap();
    edit(&mut g, "burned", &["2500"]).unwrap();
    assert_eq!(FlowerGenerator::decode(&g.encode()).unwrap(), g);
    assert_eq!(g.dismantle(None).unwrap(), b"items:sapling*6");
}

#[test]
fn thermal_pile_needs_a_hot_and_a_cold_side() {
    let mut g = burner("thermal");
    assert_eq!(g.view().world_requests().len(), 1);
    assert_eq!(g.view().max_output(), 0);
    let stone = "base:stone";
    let answer = ["0", "base:lava", "base:water", stone, stone, stone, stone];
    edit(&mut g, "world", &answer).unwrap();
    assert_eq!(g.view().max_output(), 9);
    g.advance(0, 2000, 0);
    let dry = ["1", "base:lava", stone, stone, stone, stone, stone];
    edit(&mut g, "world", &dry).unwrap();
    assert_eq!(g.view().max_output(), 0);
    assert_eq!(GeneratorKind::Thermal.fuels().len(), 0);
}

#[test]
fn decay_stack_asks_each_essence_in_turn() {
    let mut g = burner("decay");
    let first = g.view().need().unwrap().0;
    g.advance(0, 1000, 0);
    let second = g.view().need().unwrap().0;
    assert_ne!(first, second);
    edit(&mut g, "fill", &[&second, "5"]).unwrap();
    assert_eq!(g.view().offer_mu(), 50_000);
    assert_eq!(g.view().accepts("straw"), 0);
    assert_eq!(FlowerGenerator::decode(&g.encode()).unwrap(), g);
}
