//! 两格长的床：放床尾占两格，拆哪一半都整张走，床头放不下就整张不放。

use super::*;
use crate::BED_NO_ROOM;

fn host() -> Host {
    let mut h = Host::new(&[[0, 0, 0]]);
    let stone = h.id("base:stone");
    for x in 3..8 {
        for z in 3..8 {
            h.run(place([x, 1, z], stone), 1).unwrap();
        }
    }
    h
}

#[test]
fn the_head_follows_the_facing_and_either_half_removes_both() {
    let foot = [5, 2, 5];
    for (suffix, head) in [
        ("", [5, 2, 6]),
        (":east", [4, 2, 5]),
        (":south", [5, 2, 4]),
        (":west", [6, 2, 5]),
    ] {
        for hit in [foot, head] {
            let mut h = host();
            let bed = h.id(&format!("base:bed{suffix}"));
            h.run(place(foot, bed), 2).unwrap();
            assert_eq!(h.block(head), Some(h.id(&format!("base:bed_head{suffix}"))));
            h.run(
                Intent::Remove {
                    pos: hit,
                    expect: None,
                },
                3,
            )
            .unwrap();
            assert_eq!(h.block(foot), Some(AIR), "{suffix}");
            assert_eq!(h.block(head), Some(AIR), "{suffix}");
        }
    }
}

#[test]
fn a_taken_or_floating_head_cell_refuses_the_bed() {
    let mut h = host();
    let (bed, stone) = (h.id("base:bed"), h.id("base:stone"));
    h.run(place([5, 2, 6], stone), 2).unwrap();
    assert_eq!(
        place_err(&mut h, [5, 2, 5], bed),
        Reject::Invalid(BED_NO_ROOM)
    );
    // 床头脚下是空的。
    assert_eq!(
        place_err(&mut h, [5, 2, 7], bed),
        Reject::Invalid(BED_NO_ROOM)
    );
    let head = h.id("base:bed_head");
    assert!(matches!(
        place_err(&mut h, [4, 2, 4], head),
        Reject::Invalid(_)
    ));
}
