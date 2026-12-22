//! 使用方块：放置扣料、视线贴面、手持与目标核对。
mod basekit;

use basekit::terrain::{DIRT, STONE};
use basekit::*;
use mw_actions::{spec, Action, OpKind};
use mw_runtime::action::{Place, Reason, Reject};

/// 点在正前方石块（`AHEAD`）靠近玩家的面（-z），放到它前面一格。
fn place(hand: u8) -> Action {
    Action::UseBlock {
        pos: AHEAD,
        face: 5,
        hand,
        look: mw_actions::LOOK_NONE,
    }
}

fn world_with_wall() -> World {
    let mut w = World::new();
    w.join(ME, &[("dirt", 3)]);
    w.put_block(AHEAD, STONE);
    w
}

#[test]
fn placing_consumes_one_and_sets_block() {
    let mut w = world_with_wall();
    let req = w.request(ME, place(0));
    let out = w.exec(&req).unwrap();
    assert_eq!(w.terrain.blocks.get(&[0, 65, 1]), Some(&DIRT));
    assert_eq!(w.count_in_inv(ME, "dirt"), 2);
    let burns: Vec<_> = out
        .ledger
        .0
        .iter()
        .filter(|(_, p, _)| matches!(p, Place::Burn(_)))
        .collect();
    assert_eq!(burns.len(), 1);
    assert_eq!(burns[0].1, Place::Burn(Reason::Consume));
    assert!(out
        .ledger
        .check_conservation(spec(OpKind::UseBlock).allowed)
        .is_ok());
    assert_eq!(out.touched.len(), 2);
    assert_eq!(out.handoff, None);
}

#[test]
fn second_placement_into_the_same_cell_is_rejected() {
    let mut w = world_with_wall();
    let first = w.request(ME, place(0));
    w.exec(&first).unwrap();
    let before = w.digest();
    let again = w.request(ME, place(0));
    assert!(w.exec(&again).is_err());
    assert_eq!(w.digest(), before);
    assert_eq!(w.count_in_inv(ME, "dirt"), 2);
}

#[test]
fn rejected_placements_change_nothing() {
    let mut w = world_with_wall();
    // 手编号无效、非方块手持、手中无物都不能放。
    let bad = w.request(ME, place(2));
    assert!(matches!(w.exec(&bad), Err(Reject::Invalid(_))));
    let off = w.request(ME, place(1));
    assert_eq!(w.exec(&off).unwrap_err(), Reject::Missing);
    w.join(ME, &[("pick_stone", 1)]);
    let tool = w.request(ME, place(0));
    assert!(matches!(w.exec(&tool), Err(Reject::Invalid(_))));
    w.join(ME, &[]);
    let empty = w.request(ME, place(0));
    assert_eq!(w.exec(&empty).unwrap_err(), Reject::Missing);
    w.join(ME, &[("dirt", 3)]);
    // 坏面编号。
    let face = w.request(
        ME,
        Action::UseBlock {
            pos: AHEAD,
            face: 9,
            hand: 0,
            look: mw_actions::LOOK_NONE,
        },
    );
    assert!(matches!(w.exec(&face), Err(Reject::Invalid(_))));
    assert_eq!(w.terrain.blocks.len(), 1);
    assert_eq!(w.count_in_inv(ME, "dirt"), 3);
}

#[test]
fn out_of_reach_and_wrong_side_are_rejected() {
    let mut w = world_with_wall();
    w.put_block([0, 65, 30], STONE);
    let far = w.request(
        ME,
        Action::UseBlock {
            pos: [0, 65, 30],
            face: 5,
            hand: 0,
            look: mw_actions::LOOK_NONE,
        },
    );
    assert_eq!(w.exec(&far).unwrap_err(), Reject::OutOfReach);
    // 点石块背面（+z）：目标在石块后面，被石块挡住，射线首个命中不与目标相邻。
    let back = w.request(
        ME,
        Action::UseBlock {
            pos: AHEAD,
            face: 4,
            hand: 0,
            look: mw_actions::LOOK_NONE,
        },
    );
    assert_eq!(w.exec(&back).unwrap_err(), Reject::NoLineOfSight);
    assert_eq!(w.count_in_inv(ME, "dirt"), 3);
    assert_eq!(w.terrain.blocks.len(), 2);
}

#[test]
fn off_hand_placement_consumes_from_the_off_hand_only() {
    let mut w = world_with_wall();
    w.set_off(ME, "dirt", 2);
    let req = w.request(ME, place(1));
    let out = w.exec(&req).unwrap();
    assert_eq!(w.terrain.blocks.get(&[0, 65, 1]), Some(&DIRT));
    assert_eq!(w.off_count(ME), 1);
    assert_eq!(w.count_in_inv(ME, "dirt"), 3, "主手那份不动");
    assert!(out
        .ledger
        .check_conservation(spec(OpKind::UseBlock).allowed)
        .is_ok());
}

#[test]
fn creative_placement_keeps_the_stack_and_still_checks_the_target() {
    let mut w = World::new();
    w.go_creative(ME, &[("dirt", 1)]);
    w.put_block(AHEAD, STONE);
    let req = w.request(ME, place(0));
    let out = w.exec(&req).unwrap();
    assert_eq!(w.terrain.blocks.get(&[0, 65, 1]), Some(&DIRT));
    assert_eq!(w.count_in_inv(ME, "dirt"), 1, "创造模式不扣料");
    assert!(out
        .ledger
        .0
        .iter()
        .all(|(_, p, _)| !matches!(p, Place::Burn(_) | Place::Mint(_))));
    let again = w.request(ME, place(0));
    assert!(w.exec(&again).is_err(), "目标格已被占用仍然拒绝");
}

fn slab_at(look: u8, face: u8) -> Action {
    Action::UseBlock {
        pos: AHEAD,
        face,
        hand: 0,
        look,
    }
}

#[test]
fn the_placement_code_picks_the_state_variant_and_only_that_family() {
    use basekit::terrain::{SLAB, SLAB_TOP};
    use mw_world::{Face, Placement};
    let code = |hit_y: f32| {
        Placement {
            horizontal: Face::PosX,
            vertical: None,
            hit_face: Face::NegZ,
            hit_y,
        }
        .to_code()
    };
    for (look, want) in [(code(0.1), SLAB), (code(0.9), SLAB_TOP)] {
        let mut w = World::new();
        w.join(ME, &[("slab", 2)]);
        w.put_block(AHEAD, STONE);
        let req = w.request(ME, slab_at(look, 5));
        w.exec(&req).unwrap();
        assert_eq!(w.terrain.blocks.get(&[0, 65, 1]), Some(&want));
        assert_eq!(w.count_in_inv(ME, "slab"), 1, "只扣手持的一件");
    }
    // 不属于状态族的手持物不受编码影响。
    let mut w = world_with_wall();
    let req = w.request(ME, slab_at(code(0.9), 5));
    w.exec(&req).unwrap();
    assert_eq!(w.terrain.blocks.get(&[0, 65, 1]), Some(&DIRT));
}

#[test]
fn a_bad_placement_code_is_refused_without_a_trace() {
    let mut w = World::new();
    w.join(ME, &[("slab", 2)]);
    w.put_block(AHEAD, STONE);
    let before = w.digest();
    for bad in [slab_at(0b1100, 5), slab_at(0, 9)] {
        let req = w.request(ME, bad);
        assert!(w.exec(&req).is_err(), "{bad:?}");
    }
    assert_eq!(w.digest(), before);
}

#[test]
fn placing_the_same_replaceable_flower_rejects_without_consuming() {
    use basekit::terrain::FLOWER;
    let target = [0, 65, 1];
    let click = [0, 65, 0];
    let mut w = World::new();
    w.join(ME, &[("flower", 2)]);
    w.put_block(target, FLOWER);
    let before = w.digest();
    let same = w.request(
        ME,
        Action::UseBlock {
            pos: click,
            face: 4,
            hand: 0,
            look: mw_actions::LOOK_NONE,
        },
    );
    assert_eq!(
        w.exec(&same).unwrap_err(),
        Reject::Invalid("目标格已是相同方块")
    );
    assert_eq!(w.digest(), before);
    assert_eq!(w.count_in_inv(ME, "flower"), 2);
    // 不同方块仍可替换可替换植物。
    w.join(ME, &[("dirt", 2)]);
    let replace = w.request(
        ME,
        Action::UseBlock {
            pos: click,
            face: 4,
            hand: 0,
            look: mw_actions::LOOK_NONE,
        },
    );
    w.exec(&replace).unwrap();
    assert_eq!(w.terrain.blocks.get(&target), Some(&DIRT));
    assert_eq!(w.count_in_inv(ME, "dirt"), 1);
}
