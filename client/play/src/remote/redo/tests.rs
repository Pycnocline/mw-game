use super::*;
use mw_player::testing::GridView;

fn walk(view: &GridView, from: Vec3, steps: &[Vec3]) -> Vec3 {
    let cfg = PlayerConfig::default();
    steps
        .iter()
        .fold(from.as_dvec3(), |pos, &by| {
            retry(view, &cfg, cfg.height, false, pos, by)
        })
        .as_vec3()
}

#[test]
fn replaying_on_open_ground_ends_where_the_walk_ended() {
    let steps = [Vec3::new(0.1, 0., 0.05); 20];
    let end = walk(&GridView::flat(), Vec3::new(0.5, 0., 0.5), &steps);
    assert!(end.distance(Vec3::new(2.5, 0., 1.5)) < 1e-3, "{end}");
}

#[test]
fn replaying_never_passes_through_a_block_that_turned_up() {
    let mut view = GridView::flat();
    for y in 0..3 {
        view.block(2, y, 0);
    }
    let steps = [Vec3::new(0.2, 0., 0.); 20];
    let end = walk(&view, Vec3::new(0.5, 0., 0.5), &steps);
    let radius = PlayerConfig::default().radius;
    assert!(end.x + radius <= 2. && end.x > 1.5, "{end}");
}

#[test]
fn replaying_a_jump_lands_on_the_block() {
    let mut view = GridView::flat();
    view.block(1, 0, 0);
    let up = [Vec3::new(0., 0.3, 0.); 4];
    let over = [Vec3::new(0.2, 0., 0.); 5];
    let down = [Vec3::new(0., -0.3, 0.); 4];
    let steps: Vec<_> = up.into_iter().chain(over).chain(down).collect();
    let end = walk(&view, Vec3::new(0.5, 0., 0.5), &steps);
    assert!(
        (end.x - 1.5).abs() < 1e-3 && (end.y - 1.).abs() < 0.01,
        "{end}"
    );
}

#[test]
fn the_camera_closes_a_small_gap_smoothly_and_jumps_a_large_one() {
    let camera = Camera {
        eye: DVec3::ZERO,
        yaw: 0.,
        pitch: 0.,
        fov_scale: 1.,
    };
    let mut slip = Slip::default();
    slip.moved(Vec3::new(1., 0., 0.), Vec3::ZERO);
    let mut last = 1.0;
    for _ in 0..12 {
        let x = slip.follow(camera, 1. / 60.).eye.x;
        assert!(x < last && last - x < 0.3, "{last} 到 {x}");
        last = x;
    }
    assert!(last < 0.05, "{last}");
    slip.moved(Vec3::new(9., 0., 0.), Vec3::ZERO);
    assert_eq!(slip.follow(camera, 0.).eye, DVec3::ZERO);
}

#[test]
fn replaying_while_crouching_keeps_edge_guard() {
    let mut view = GridView {
        floor_y: -10,
        ..Default::default()
    };
    view.block(0, 0, 0);
    let cfg = PlayerConfig::default();
    let steps = [Vec3::new(0.2, 0., 0.); 10];
    let end = steps
        .iter()
        .fold(glam::DVec3::new(0.5, 1., 0.5), |pos, &by| {
            retry(&view, &cfg, cfg.crouch_height, true, pos, by)
        });
    assert!(end.x <= 1.35 && (end.y - 1.).abs() < 1e-3, "{end}");
}
