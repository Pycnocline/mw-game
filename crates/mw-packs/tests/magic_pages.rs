//! 熬釜与蒸馏器的站点页数据源：出货视图与交料命令对得上物品登记名。
#![cfg(feature = "magic")]

use mw_mod_magic::{BrewCauldron, HerbDistillery};
use mw_runtime::sites::world_link::Stocked;
use mw_runtime::sites::Site;

#[test]
fn brew_takes_materials_and_hands_out_potions() {
    let mut pot = BrewCauldron::place(&[]).unwrap();
    assert_eq!(pot.view().accepts("brew_base_swift"), 1);
    assert_eq!(pot.view().accepts("brew_mod_extend"), 0);
    pot.edit("store", &["brew_base_swift", "1"]).unwrap();
    assert!(pot.view().accepts("brew_mod_extend") > 0);
    pot.edit("store", &["brew_mod_extend", "1"]).unwrap();
    pot.edit("finish", &[]).unwrap();
    assert_eq!(pot.view().stock(), vec![("potion_swift".to_owned(), 1)]);
    // 别的药没出完时不能换基料出药。
    pot.edit("store", &["brew_base_light", "1"]).unwrap();
    assert!(pot.edit("finish", &[]).is_err());
    let back = BrewCauldron::decode(&pot.encode()).unwrap();
    assert_eq!(back.view().stock(), pot.view().stock());
    pot.edit("unload", &["potion_swift", "1"]).unwrap();
    pot.edit("finish", &[]).unwrap();
    assert_eq!(pot.view().stock(), vec![("potion_light".to_owned(), 1)]);
}

#[test]
fn still_takes_herbs_and_hands_out_extract() {
    let mut still = HerbDistillery::place(&[]).unwrap();
    let room = still.view().accepts("herb_bundle");
    assert!(still
        .edit("store", &["herb_bundle", &(room + 1).to_string()])
        .is_err());
    still.edit("store", &["herb_bundle", "2"]).unwrap();
    still.edit("water", &["100"]).unwrap();
    still.edit("power", &["1"]).unwrap();
    still.edit("start", &[]).unwrap();
    still.advance(0, 30_000, 1);
    let made = still.view().stock()[0].1;
    assert!(made > 0);
    still
        .edit("unload", &["herb_extract", &made.to_string()])
        .unwrap();
    assert_eq!(still.view().stock()[0].1, 0);
}
