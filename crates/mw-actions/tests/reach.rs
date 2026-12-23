//! 触达与视线。

use mw_actions::reach::{
    block_reach, check_aim, check_aim_within, check_pickup, check_reach, check_sight, Sight,
    PICKUP_REACH,
};
use mw_player::{raycast, Medium, VoxelView};
use mw_runtime::action::Reject;
use mw_world::state::Aabb;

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
    assert_eq!(
        check_reach([f32::INFINITY, 1.5, 0.5], [0; 3], 5.0),
        Err(Reject::OutOfReach)
    );
    assert_eq!(
        check_reach(EYE, [1, 1, 0], f32::NAN),
        Err(Reject::OutOfReach)
    );
    assert_eq!(
        check_reach(EYE, [1, 1, 0], f32::INFINITY),
        Err(Reject::OutOfReach)
    );
    assert_eq!(check_reach(EYE, [0, 1, 0], -0.1), Err(Reject::OutOfReach));
}

#[test]
fn reach_measures_nearest_point_on_target_cube() {
    let limit = block_reach();
    // 轴向极限距离：近面 x=5 距眼位 4.8 <= 5.0，中心 x=5.5 距眼位 5.3 > 5.0。
    assert_eq!(check_reach([0.2, 1.5, 0.5], [5, 1, 0], limit), Ok(()));
    // 精确表面边界：近面距眼位恰好 5.0。
    assert_eq!(check_reach([0.0, 1.5, 0.5], [5, 1, 0], limit), Ok(()));
    // 对角极限距离：目标格 [5, 4, 0] 最近角 (5, 4, 0) 到眼位 (2, 0.5, 0) 距离 sqrt(9 + 12.25) ≈ 4.61 <= 5.0。
    // 到中心 (5.5, 4.5, 0.5) 距离 sqrt(12.25 + 16 + 0.25) ≈ 5.34 > 5.0。
    assert_eq!(check_reach([2.0, 0.5, 0.0], [5, 4, 0], limit), Ok(()));
    // 对角超距：最近角 (5, 4, 0) 到眼位 (1.5, 0.4, 0) 距离 sqrt(12.25 + 12.96) ≈ 5.021 > 5.0 + REACH_EPS。
    assert_eq!(
        check_reach([1.5, 0.4, 0.0], [5, 4, 0], limit),
        Err(Reject::OutOfReach)
    );
    // 明显超距：最近面距离 5.05 > 5.0 + REACH_EPS。
    assert_eq!(
        check_reach([-0.05, 1.5, 0.5], [5, 1, 0], limit),
        Err(Reject::OutOfReach)
    );
}

#[test]
fn raycast_and_check_aim_agree_at_extreme_reach() {
    struct Single {
        target: glam::IVec3,
        local: Option<mw_player::Aabb>,
    }
    impl VoxelView for Single {
        fn medium(&self, cell: glam::IVec3) -> Medium {
            if cell == self.target {
                Medium::Solid
            } else {
                Medium::Air
            }
        }
        fn selection_boxes(&self, cell: glam::IVec3) -> Option<Vec<mw_player::Aabb>> {
            (cell == self.target)
                .then_some(self.local)
                .flatten()
                .map(|b| vec![b])
        }
    }

    let reach = block_reach();
    // 整格方块：近面 4.8 <= 5.0，中心 5.3 > 5.0。
    let eye = [0.2, 1.5, 0.5];
    let target = [5, 1, 0];
    let full_view = Single {
        target: glam::IVec3::from_array(target),
        local: None,
    };
    let hit = raycast(
        &full_view,
        glam::Vec3::from_array(eye),
        glam::Vec3::X,
        reach,
    )
    .expect("射线应当命中整格方块");
    assert_eq!(hit.cell.to_array(), target);
    let full_boxes = |p: [i32; 3]| {
        if p == target {
            vec![Aabb::FULL]
        } else {
            Vec::new()
        }
    };
    assert_eq!(
        check_aim_within(reach, eye, target, Sight::Block, &full_boxes),
        Ok(())
    );

    // 薄方块：选择盒在格内 x=[13/32, 19/32]（≈[0.406, 0.594]），
    // 眼位 x=0.45 时选择盒近面 4.956 <= 5.0，整格中心 5.05 > 5.0。
    let thin_target = [5, 1, 0];
    let thin_eye = [0.45, 1.5, 0.5];
    let thin_box = Aabb::new([13, 0, 0], [19, 32, 32]);
    let (lo, hi) = thin_box.to_f32();
    let thin_view = Single {
        target: glam::IVec3::from_array(thin_target),
        local: Some(mw_player::Aabb {
            min: glam::Vec3::from(lo).as_dvec3(),
            max: glam::Vec3::from(hi).as_dvec3(),
        }),
    };
    let thin_hit = raycast(
        &thin_view,
        glam::Vec3::from_array(thin_eye),
        glam::Vec3::X,
        reach,
    )
    .expect("射线应当命中薄方块");
    assert_eq!(thin_hit.cell.to_array(), thin_target);
    let thin_boxes = |p: [i32; 3]| {
        if p == thin_target {
            vec![Aabb::FULL]
        } else {
            Vec::new()
        }
    };
    assert_eq!(
        check_aim_within(reach, thin_eye, thin_target, Sight::Block, &thin_boxes),
        Ok(())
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
