//! 占好几格的整机：整台放、整台拆，差一格都不放。

use super::*;

const CELLS: [[i32; 3]; 2] = [[1, 0, 0], [0, 2, 0]];

fn host() -> (Host, BlockId) {
    let mut h = Host::new(&[[0, 0, 0], [1, 0, 0]]);
    let def = BlockDef::solid("base:mill", 0);
    let mill = h.reg.register_body(def, &CELLS).unwrap();
    (h, mill)
}

fn remove(pos: BlockPos) -> Intent {
    Intent::Remove { pos, expect: None }
}

#[test]
fn any_cell_removes_the_whole_machine() {
    let cells = [[15, 0, 3], [16, 0, 3], [15, 2, 3]];
    for hit in cells {
        let (mut h, mill) = host();
        let touched = h.run(place(cells[0], mill), 1).unwrap();
        assert_eq!(touched, vec![[0, 0, 0], [1, 0, 0]], "跨区块也一起写");
        assert_eq!(h.block(cells[0]), Some(mill));
        assert!(cells.iter().all(|c| home(&h, *c) == cells[0]));
        h.run(remove(hit), 2).unwrap();
        assert!(cells.iter().all(|c| h.block(*c) == Some(AIR)), "{hit:?}");
    }
}

#[test]
fn one_taken_cell_refuses_the_whole_machine() {
    let (mut h, mill) = host();
    let stone = h.id("base:stone");
    h.run(place([5, 2, 5], stone), 1).unwrap();
    assert_eq!(place_err(&mut h, [5, 0, 5], mill), Reject::Invalid(NO_ROOM));
    assert_eq!(h.block([5, 0, 5]), Some(AIR));
    // 转半圈后伸向另一边，上面那格仍被占。
    let south = BlockId(mill.0 + 2);
    assert_eq!(
        place_err(&mut h, [5, 0, 5], south),
        Reject::Invalid(NO_ROOM)
    );
    // 伸进没加载的区块也不放。
    assert_eq!(place_err(&mut h, [31, 0, 5], mill), Reject::Missing);
}

#[test]
fn a_filler_cannot_be_placed_by_hand_and_a_stray_one_is_just_itself() {
    let (mut h, _) = host();
    let fill = h.id(&mw_world::body::fill_name([1, 0, 0]));
    assert!(matches!(
        place_err(&mut h, [4, 0, 4], fill),
        Reject::Invalid(_)
    ));
    h.set([4, 0, 4], fill);
    assert_eq!(home(&h, [4, 0, 4]), [4, 0, 4]);
    h.run(remove([4, 0, 4]), 1).unwrap();
    assert_eq!(h.block([4, 0, 4]), Some(AIR));
}
