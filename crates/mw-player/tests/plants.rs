use glam::{IVec3, Vec3};
use mw_player::testing::GridView;
use mw_player::{raycast, right_click, Aabb, UseAction, VoxelView};

#[test]
fn a_plant_stops_the_ray_and_right_click_replaces_it() {
    let mut w = GridView::flat();
    w.plants.insert(IVec3::new(0, 1, -2));
    w.block(0, 1, -4);
    let hit = raycast(&w, Vec3::new(0.5, 1.5, 0.5), Vec3::NEG_Z, 6.0).unwrap();
    assert_eq!(
        hit.cell,
        IVec3::new(0, 1, -2),
        "射线停在花草上，不穿到后面的方块"
    );
    let body = Aabb::from_feet(Vec3::new(5.0, 1.0, 5.0), 0.3, 1.8);
    let act = right_click(&w, &hit, false, true, &body);
    assert_eq!(
        act,
        Some(UseAction::Place(IVec3::new(0, 1, -2))),
        "放方块直接替换花草"
    );
    assert_eq!(w.break_seconds(hit.cell), Some(1.0), "花草能被挖");
}

#[test]
fn a_plain_air_cell_is_not_selectable() {
    let w = GridView::flat();
    assert!(raycast(&w, Vec3::new(0.5, 1.5, 0.5), Vec3::NEG_Z, 6.0).is_none());
}
