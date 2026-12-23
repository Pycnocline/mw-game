use super::map_draw::full_rect;
use super::tests::rig;
use mw_play::docks::DockPoint;

fn dock(x: f32, z: f32) -> DockPoint {
    DockPoint {
        number: 1,
        name_key: "structure.dock.star_forge_platform",
        feet: glam::Vec3::new(x, 64., z),
        up: glam::Vec3::Y,
        powered: true,
    }
}

#[test]
fn a_dock_off_the_map_is_clickable_at_the_edge() {
    let (mut o, ..) = rig();
    let here = glam::Vec3::new(10.5, 64., -3.2);
    let screen = (800., 600.);
    let (x, _, w, h) = full_rect(screen);
    let far = dock(here.x + 100_000., here.z);
    o.docks = vec![far.clone()];
    assert_eq!(o.dock_at_hover(screen, here), None, "鼠标不在地图上");
    let (_, y, ..) = full_rect(screen);
    o.map.hover = Some((x + w - 10., y + h / 2.));
    assert_eq!(o.dock_at_hover(screen, here), Some(far));
    o.map.hover = Some((x + w / 2., y + h / 2.));
    assert_eq!(o.dock_at_hover(screen, here), None);
}
