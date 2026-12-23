//! 离原点很远时，掉落系统的地面高度要原样存读（Issue #2474）。
//! 掉落物自身位置仍是单精度，归 #2475、#2476。

mod common;

use common::items;
use mw_mod_drops::DropsSystem;
use mw_runtime::{Coord, System};

#[test]
fn far_ground_height_survives_reload() {
    let mut heights: Vec<i64> = vec![0, 1_000_000_000, -1_000_000_000];
    if std::mem::size_of::<Coord>() > 4 {
        heights.extend([99_900_000_000, -99_900_000_000]);
    }
    for y in heights {
        let y = Coord::try_from(y).unwrap();
        let s = DropsSystem::with_ground(y, 64).unwrap().with_items(items());
        let saved = s.save();
        let back = DropsSystem::empty()
            .with_items(items())
            .restore(s.version(), &saved)
            .unwrap();
        assert_eq!(back.save(), saved, "高度 {y}");
        let other = DropsSystem::with_ground(0, 64).unwrap().with_items(items());
        assert_eq!(y == 0, other.save() == saved, "高度 {y} 要写进存档");
    }
}
