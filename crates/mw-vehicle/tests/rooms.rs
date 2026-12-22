//! 舱室搜索：哪里进水、哪里存气。
mod common;
use common::{boat, slab};
use mw_vehicle::{rooms, Cell, Part};

#[test]
fn open_boat_has_one_hold_up_to_its_rim() {
    let r = rooms(&boat());
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].cells.len(), 3 * 2 * 7);
    assert!(r[0].lip.is_some() && !r[0].gas);
}

#[test]
fn hole_in_the_side_drains_everything_above_it() {
    let mut g = boat();
    g.remove([2, 1, 0]);
    assert!(rooms(&g).is_empty(), "洞和舱底一样高，存不住");
}

#[test]
fn sealed_cloth_is_gas_and_sealed_wood_is_not() {
    let shell = |cell| {
        let mut g = slab([4, 4, 4], cell);
        for x in 1..3 {
            for y in 1..3 {
                for z in 1..3 {
                    g.remove([x, y, z]);
                }
            }
        }
        rooms(&g)
    };
    let cloth = shell(Cell::part(0.04, 20.0, Part::Envelope));
    assert!(cloth.len() == 1 && cloth[0].gas && cloth[0].lip.is_none());
    assert_eq!(cloth[0].cells.len(), 8);
    assert!(!shell(Cell::block(0.5, 20.0))[0].gas);
}
