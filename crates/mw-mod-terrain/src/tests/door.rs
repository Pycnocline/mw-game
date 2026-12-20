//! 木门两半：放置、切换、拆除与跨区块。

use super::{place, place_err, Host};
use crate::*;
use mw_runtime::{Domain, Reject, ScopeKey};
use mw_sandbox::doors;
use mw_world::AIR;

#[test]
fn door_has_two_halves_in_one_plan() {
    let mut h = Host::new(&[[0, 0, 0]]);
    let (lc, uc) = (
        h.id(doors::WOODEN_DOOR_LOWER_CLOSED),
        h.id(doors::WOODEN_DOOR_UPPER_CLOSED),
    );
    let (lo, uo) = (
        h.id(doors::WOODEN_DOOR_LOWER_OPEN),
        h.id(doors::WOODEN_DOOR_UPPER_OPEN),
    );
    let low = [4, 5, 4];
    let up = [4, 6, 4];
    let checked = TerrainDomain::check(&h, &place(low, lc)).unwrap();
    assert_eq!(checked.plan.sets, vec![(low, lc), (up, uc)]);
    h.run(place(low, lc), 1).unwrap();
    assert_eq!((h.block(low), h.block(up)), (Some(lc), Some(uc)));
    // 切换：两半同一次提交，修订只加一。
    let rev = h.state.rev([0, 0, 0]);
    h.run(
        Intent::DoorToggle {
            lower: low,
            expect: Some(rev),
        },
        2,
    )
    .unwrap();
    assert_eq!((h.block(low), h.block(up)), (Some(lo), Some(uo)));
    assert_eq!(h.state.rev([0, 0, 0]), rev + 1);
    h.run(
        Intent::DoorToggle {
            lower: low,
            expect: None,
        },
        3,
    )
    .unwrap();
    assert_eq!((h.block(low), h.block(up)), (Some(lc), Some(uc)));
    // 从上半拆，下半一并拆。
    h.run(
        Intent::Remove {
            pos: up,
            expect: None,
        },
        4,
    )
    .unwrap();
    assert_eq!((h.block(low), h.block(up)), (Some(AIR), Some(AIR)));
    // 不成对不能切换，上半不能单独放。
    assert_eq!(
        TerrainDomain::check(
            &h,
            &Intent::DoorToggle {
                lower: low,
                expect: None
            }
        )
        .unwrap_err(),
        Reject::Missing
    );
    assert!(TerrainDomain::check(&h, &place(low, uc)).is_err());
}

#[test]
fn door_across_chunk_boundary_pins_both_chunks() {
    let mut h = Host::new(&[[0, 0, 0], [0, 1, 0]]);
    let lc = h.id(doors::WOODEN_DOOR_LOWER_CLOSED);
    let checked = TerrainDomain::check(&h, &place([0, 15, 0], lc)).unwrap();
    let keys: Vec<_> = checked.writes.iter().map(|p| p.scope.key).collect();
    assert_eq!(
        keys,
        [ScopeKey::Chunk([0, 0, 0]), ScopeKey::Chunk([0, 1, 0])]
    );
    assert_eq!(
        h.run(place([0, 15, 0], lc), 1).unwrap(),
        vec![[0, 0, 0], [0, 1, 0]]
    );
    // 上半所在区块没加载时拒绝，状态不变。
    let mut h2 = Host::new(&[[0, 0, 0]]);
    assert_eq!(place_err(&mut h2, [0, 15, 0], lc), Reject::Missing);
    assert_eq!(h2.block([0, 15, 0]), Some(AIR));
}
