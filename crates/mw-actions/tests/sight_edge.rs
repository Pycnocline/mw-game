//! 视线细粒度面边界兜底采样：边缘窄条与狭缝放行，完全遮挡仍拒绝。

use glam::{IVec3, Vec3};
use mw_actions::reach::{check_sight, check_sight_shaped, Sight, SightBoxes};
use mw_player::{raycast, Medium, VoxelView};
use mw_runtime::action::Reject;
use mw_world::state::Aabb;

struct ShapedView<'a, 'b>(&'a SightBoxes<'b>);

impl VoxelView for ShapedView<'_, '_> {
    fn medium(&self, cell: IVec3) -> Medium {
        if (self.0)(cell.to_array()).is_empty() {
            Medium::Air
        } else {
            Medium::Solid
        }
    }

    fn selection_boxes(&self, cell: IVec3) -> Option<Vec<mw_player::Aabb>> {
        let boxes = (self.0)(cell.to_array());
        if boxes == [Aabb::FULL] {
            return None;
        }
        Some(
            boxes
                .into_iter()
                .map(|b| {
                    let (min, max) = b.to_f32();
                    mw_player::Aabb {
                        min: Vec3::from(min).as_dvec3(),
                        max: Vec3::from(max).as_dvec3(),
                    }
                })
                .collect(),
        )
    }
}

fn full_view(solid: &'static [[i32; 3]]) -> impl Fn([i32; 3]) -> Vec<Aabb> {
    move |p| {
        if solid.contains(&p) {
            vec![Aabb::FULL]
        } else {
            Vec::new()
        }
    }
}

#[test]
fn full_block_visible_only_through_outer_strip_is_accepted() {
    // 眼位绕过 `[2, 1, 1]` 拐角，仅能看到 `[3, 1, 0]` 的 `z < 0.05` 窄条；
    // 全部 15 个粗采样点（`0.1`、`0.5`、`0.9`）都会先命中 `[2, 1, 1]`。
    let eye = [0.5_f32, 1.5, 2.425];
    let target = [3, 1, 0];
    const WORLD: &[[i32; 3]] = &[[2, 1, 1], [3, 1, 1], [3, 1, 0]];
    let solid = |p: [i32; 3]| WORLD.contains(&p);
    let boxes = full_view(WORLD);

    // 玩家射线瞄向 `[3, 1, 0]` 的 `z = 0.03` 边缘，确实命中目标格。
    let origin = Vec3::from_array(eye);
    let dir = Vec3::new(3.0, 1.5, 0.03) - origin;
    let hit = raycast(&ShapedView(&boxes), origin.as_dvec3(), dir, 5.0)
        .expect("射线应当穿过边缘命中目标");
    assert_eq!(hit.cell.to_array(), target);

    assert_eq!(check_sight(eye, target, Sight::Block, &solid), Ok(()));
    assert_eq!(
        check_sight_shaped(eye, target, Sight::Block, &boxes),
        Ok(())
    );
}

#[test]
fn shaped_occluder_leaving_outer_edge_strip_is_accepted() {
    // `[2, 1, 0]` 挡住 `y in [2/32, 30/32]`（覆盖 `[0.0625, 0.9375]`），
    // 仅留底部 `[0, 0.0625)` 与顶部 `(0.9375, 1.0]` 的 `< 0.1` 外缘窄条。
    let eye = [0.5_f32, 1.04, 0.5];
    let target = [3, 1, 0];
    let boxes = |p: [i32; 3]| match p {
        [3, 1, 0] => vec![Aabb::FULL],
        [2, 1, 0] => vec![Aabb::new([0, 2, 0], [32, 30, 32])],
        _ => Vec::new(),
    };

    let origin = Vec3::from_array(eye);
    let dir = Vec3::new(3.0, 1.04, 0.5) - origin;
    let hit = raycast(&ShapedView(&boxes), origin.as_dvec3(), dir, 5.0)
        .expect("射线应当从边缘窄条命中目标");
    assert_eq!(hit.cell.to_array(), target);

    assert_eq!(
        check_sight_shaped(eye, target, Sight::Block, &boxes),
        Ok(())
    );
}

#[test]
fn narrow_slit_between_partial_blocks_is_accepted() {
    // 两块半/局部方块在 `y in [7/32, 9/32]`（`[0.21875, 0.28125]`）间留出狭缝，
    // 避开全部 15 个粗采样点（`0.1`、`0.5`、`0.9`），但 `EDGE_GRID` 的 `0.25` 可穿过。
    let eye = [0.5_f32, 1.25, 0.5];
    let target = [3, 1, 0];
    let boxes = |p: [i32; 3]| match p {
        [3, 1, 0] => vec![Aabb::FULL],
        [2, 1, 0] => vec![
            Aabb::new([0, 0, 0], [32, 7, 32]),
            Aabb::new([0, 9, 0], [32, 32, 32]),
        ],
        _ => Vec::new(),
    };

    let origin = Vec3::from_array(eye);
    let dir = Vec3::new(3.0, 1.25, 0.5) - origin;
    let hit = raycast(&ShapedView(&boxes), origin.as_dvec3(), dir, 5.0)
        .expect("射线应当穿过狭缝命中目标");
    assert_eq!(hit.cell.to_array(), target);

    assert_eq!(
        check_sight_shaped(eye, target, Sight::Block, &boxes),
        Ok(())
    );
}

#[test]
fn sealed_wall_still_rejects_block_sight() {
    let eye = [0.5_f32, 1.5, 0.5];
    let target = [3, 1, 0];
    let solid = |p: [i32; 3]| p[0] == 2 || p == target;
    assert_eq!(
        check_sight(eye, target, Sight::Block, &solid),
        Err(Reject::NoLineOfSight)
    );
}

#[test]
fn place_through_narrow_slit_passes_and_blocked_place_rejects() {
    // 放置目标 `[2, 1, 0]` 背靠支撑方块 `[3, 1, 0]`；前方 `[1, 1, 0]` 仅留 `y in [7/32, 9/32]` 狭缝。
    let eye = [0.5_f32, 1.25, 0.5];
    let target = [2, 1, 0];
    let slit_boxes = |p: [i32; 3]| match p {
        [3, 1, 0] => vec![Aabb::FULL],
        [1, 1, 0] => vec![
            Aabb::new([0, 0, 0], [32, 7, 32]),
            Aabb::new([0, 9, 0], [32, 32, 32]),
        ],
        _ => Vec::new(),
    };

    let origin = Vec3::from_array(eye);
    let dir = Vec3::new(3.0, 1.25, 0.5) - origin;
    let hit = raycast(&ShapedView(&slit_boxes), origin.as_dvec3(), dir, 5.0)
        .expect("射线应当穿过狭缝命中支撑方块");
    assert_eq!(hit.cell.to_array(), [3, 1, 0]);
    assert_eq!(hit.adjacent().to_array(), target);

    assert_eq!(
        check_sight_shaped(eye, target, Sight::Place, &slit_boxes),
        Ok(())
    );

    // 完全封堵时仍必须拒绝放置。
    let walled = |p: [i32; 3]| p[0] == 1 || p == [3, 1, 0];
    assert_eq!(
        check_sight(eye, target, Sight::Place, &walled),
        Err(Reject::NoLineOfSight)
    );
}
