//! F5 视角：循环顺序、背后与正面的相机位置，以及遇墙拉近。

use glam::{DVec3, Vec3};
use mw_player::testing::GridView;
use mw_player::{render_view, ViewMode, THIRD_PERSON_DISTANCE};

#[test]
fn cycles_through_three_modes() {
    let m = ViewMode::First;
    assert_eq!(m.next(), ViewMode::Back);
    assert_eq!(m.next().next(), ViewMode::Front);
    assert_eq!(m.next().next().next(), ViewMode::First);
}

#[test]
fn first_person_is_untouched() {
    let v = GridView::flat();
    let eye = DVec3::new(0., 10., 0.);
    let f = Vec3::new(0., 0., -1.);
    assert_eq!(render_view(&v, ViewMode::First, eye, f), (eye, f));
}

#[test]
fn back_and_front_with_clear_space() {
    let v = GridView::flat();
    let eye = DVec3::new(0.5, 10.5, 0.5);
    let f = Vec3::new(0., 0., -1.);
    let (p, d) = render_view(&v, ViewMode::Back, eye, f);
    assert!((p - DVec3::new(0.5, 10.5, 0.5 + f64::from(THIRD_PERSON_DISTANCE))).length() < 1e-4);
    assert_eq!(d, f);
    let (p, d) = render_view(&v, ViewMode::Front, eye, f);
    assert!((p - DVec3::new(0.5, 10.5, 0.5 - f64::from(THIRD_PERSON_DISTANCE))).length() < 1e-4);
    assert_eq!(d, -f);
}

#[test]
fn wall_pulls_camera_in_without_entering_it() {
    let mut v = GridView::flat();
    // 玩家背后 2 格处有一堵墙。
    for y in 5..20 {
        v.block(0, y, 3);
    }
    let eye = DVec3::new(0.5, 10.5, 0.5);
    let f = Vec3::new(0., 0., -1.);
    let (p, _) = render_view(&v, ViewMode::Back, eye, f);
    assert!(
        p.z < 3.0 - 0.2,
        "camera must stay in front of the wall: {p}"
    );
    assert!(p.z > eye.z, "camera is still behind the player: {p}");
}

#[test]
fn wall_right_behind_collapses_to_the_eye() {
    let mut v = GridView::flat();
    for y in 5..20 {
        v.block(0, y, 1);
    }
    let eye = DVec3::new(0.5, 10.5, 0.9);
    let (p, _) = render_view(&v, ViewMode::Back, eye, Vec3::new(0., 0., -1.));
    assert!((p - eye).length() < 0.3);
}
