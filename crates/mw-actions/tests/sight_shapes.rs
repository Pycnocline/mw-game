//! 视线核对按实际形状：整格挡住，薄方块旁边看得过去。

use mw_actions::reach::{check_sight_shaped, Sight};
use mw_world::state::Aabb;
use mw_world::{sight_boxes, BlockDef, Registry};

const EYE: [f32; 3] = [0.5, 0.5, 0.5];
const TARGET: [i32; 3] = [4, 0, 0];

fn see(between: Vec<Aabb>) -> bool {
    let boxes = move |p: [i32; 3]| match p {
        TARGET => vec![Aabb::FULL],
        [2, 0, 0] => between.clone(),
        _ => Vec::new(),
    };
    check_sight_shaped(EYE, TARGET, Sight::Block, &boxes).is_ok()
}

#[test]
fn glass_blocks_the_view_while_a_cable_core_does_not() {
    let mut reg = Registry::new();
    let mut glass = BlockDef::solid("t:glass", 0);
    glass.opaque = false;
    let glass = reg.register(glass).unwrap();
    assert_eq!(sight_boxes(&reg, glass), [Aabb::FULL]);
    assert!(!see(sight_boxes(&reg, glass)));
    assert!(see(vec![Aabb::new([11; 3], [21; 3])]));
}

#[test]
fn partial_boxes_keep_cell_faces_and_shrink_inner_ones() {
    let mut reg = Registry::new();
    let mut door = BlockDef::solid("t:door", 0);
    door.shape = reg.intern_shape(vec![Aabb::new([0, 0, 0], [32, 32, 6])]);
    let door = reg.register(door).unwrap();
    assert_eq!(sight_boxes(&reg, door), [Aabb::new([0; 3], [32, 32, 5])]);
}
