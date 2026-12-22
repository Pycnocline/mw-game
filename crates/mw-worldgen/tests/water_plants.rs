//! 含水植物：登记成“带水的植物”，拆掉后回到水源。

use mw_world::{BlockRegistry, Registry};
use mw_worldgen::Palette;

#[test]
fn sea_grass_counts_as_water_and_leaves_water_behind() {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    let grass = reg.lookup("base:sea_grass").unwrap();
    assert_eq!(reg.submerged_in(grass), Some(palette.water));
    assert_eq!(reg.submerged_in(palette.water), None);
    assert!(reg.fluid(grass).is_some_and(|f| f.is_source()));
    assert!(reg.is_liquid(grass) && !reg.is_solid(grass));
}
