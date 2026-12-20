//! 触达与视线。

use mw_actions::reach::{
    block_reach, check_aim, check_pickup, check_reach, check_sight, Sight, PICKUP_REACH,
};
use mw_runtime::action::Reject;

const EYE: [f32; 3] = [0.5, 1.6, 0.5];

fn wall(cells: &'static [[i32; 3]]) -> impl Fn([i32; 3]) -> bool {
    move |p| cells.contains(&p)
}

#[test]
fn reach_constants_follow_player_config() {
    assert_eq!(block_reach(), mw_player::PlayerConfig::default().reach);
    assert_eq!(PICKUP_REACH, 2.5);
}

#[test]
fn reach_accepts_near_and_rejects_far() {
    assert_eq!(check_reach(EYE, [3, 1, 0], block_reach()), Ok(()));
    assert_eq!(
        check_reach(EYE, [9, 1, 0], block_reach()),
        Err(Reject::OutOfReach)
    );
    assert_eq!(
        check_reach([f32::NAN; 3], [0; 3], 5.0),
        Err(Reject::OutOfReach)
    );
}

#[test]
fn pickup_uses_its_own_limit() {
    assert_eq!(check_pickup([0.0; 3], [2.4, 0.0, 0.0]), Ok(()));
    assert_eq!(
        check_pickup([0.0; 3], [2.6, 0.0, 0.0]),
        Err(Reject::OutOfReach)
    );
}

#[test]
fn first_hit_must_be_the_target() {
    let target = [3, 1, 0];
    let open = wall(&[[3, 1, 0]]);
    assert_eq!(check_sight(EYE, target, Sight::Block, &open), Ok(()));
    let blocked = wall(&[[3, 1, 0], [2, 1, 0]]);
    assert_eq!(
        check_sight(EYE, target, Sight::Block, &blocked),
        Err(Reject::NoLineOfSight)
    );
    assert_eq!(
        check_sight(EYE, target, Sight::Block, &|_| false),
        Err(Reject::NoLineOfSight)
    );
    assert_eq!(
        check_aim(EYE, [9, 1, 0], Sight::Block, &|_| true),
        Err(Reject::OutOfReach)
    );
}

#[test]
fn placement_target_is_a_neighbour_of_the_first_hit() {
    // 眼位正前方的 (2,1,0) 实心，要放的格子是它靠近玩家的一侧 (1,1,0)。
    let solid = wall(&[[2, 1, 0]]);
    assert_eq!(check_sight(EYE, [1, 1, 0], Sight::Place, &solid), Ok(()));
    // 目标本身就是实心：不能放。
    let filled = wall(&[[1, 1, 0]]);
    assert_eq!(
        check_sight(EYE, [1, 1, 0], Sight::Place, &filled),
        Err(Reject::NoLineOfSight)
    );
    // 目标前面隔了别的方块：视线被挡。
    let screen = wall(&[[2, 1, 0], [1, 1, 0], [0, 1, 0]]);
    assert!(check_sight(EYE, [1, 1, 0], Sight::Place, &screen).is_err());
}

#[test]
fn far_block_on_flat_ground_is_visible_through_its_top_face() {
    // 地面是 y <= 0 的整层实心。眼位在地面上 1.62 米，目标是较远的一格地面。
    let ground = |p: [i32; 3]| p[1] <= 0;
    let eye = [0.5, 1.62, 0.5];
    assert_eq!(check_aim(eye, [4, 0, 0], Sight::Block, &ground), Ok(()));
    // 地面方块的侧面不可见：目标在前面一格地面的后面且被挡住（上方还有一层墙）。
    let roofed = |p: [i32; 3]| p[1] <= 0 || p[1] == 1;
    assert_eq!(
        check_aim(eye, [4, 0, 0], Sight::Block, &roofed),
        Err(Reject::NoLineOfSight)
    );
}
