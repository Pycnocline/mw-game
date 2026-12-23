//! 载具掉落物脱离边界判定与速度连续交接测试。

use mw_coord::Coord;
use mw_drops::{
    outside_vehicle_bounds, release_to_outer_vel, DropEnv, Drops, FrameSample, RADIUS,
    VEHICLE_LEAVE_ABOVE,
};

#[test]
fn outside_vehicle_bounds_respects_edges_floor_hole_and_headroom() {
    let bounds = ([0, 0, 0], [4, 2, 4]);
    // 稳站在底板顶面（y = 1.125）以及高出甲板未超 3 格时仍在车内。
    assert!(!outside_vehicle_bounds([2.5, 1.0 + RADIUS, 2.5], bounds));
    assert!(!outside_vehicle_bounds([0.0, 1.0 + RADIUS, 0.0], bounds));
    assert!(!outside_vehicle_bounds(
        [2.5, 3.0 + VEHICLE_LEAVE_ABOVE - 0.1, 2.5],
        bounds
    ));
    // 滚出水平边缘超过 RADIUS。
    assert!(outside_vehicle_bounds([-RADIUS - 0.01, 1.5, 2.5], bounds));
    assert!(outside_vehicle_bounds(
        [5.0 + RADIUS + 0.01, 1.5, 2.5],
        bounds
    ));
    assert!(outside_vehicle_bounds([2.5, 1.5, -RADIUS - 0.01], bounds));
    assert!(outside_vehicle_bounds(
        [2.5, 1.5, 5.0 + RADIUS + 0.01],
        bounds
    ));
    // 从底板洞掉到底面之下。
    assert!(outside_vehicle_bounds([2.5, RADIUS - 0.01, 2.5], bounds));
    assert!(!outside_vehicle_bounds([2.5, RADIUS + 0.01, 2.5], bounds));
    // 高出甲板超过 VEHICLE_LEAVE_ABOVE。
    assert!(outside_vehicle_bounds(
        [2.5, 3.0 + VEHICLE_LEAVE_ABOVE + 0.01, 2.5],
        bounds
    ));
    // 空包围盒一律视为离开。
    assert!(outside_vehicle_bounds(
        [0.0, 0.0, 0.0],
        ([0, 0, 0], [-1, -1, -1])
    ));
}

#[test]
fn release_to_outer_vel_adds_surface_velocity_once() {
    let rel = [2.5, -1.0, 0.25];
    let surf = [8.0, 0.0, -3.0];
    let outer = release_to_outer_vel(rel, surf);
    assert_eq!(outer, [10.5, -1.0, -2.75]);

    // 确认在物理推进后掉落物按位置更新，切向速度不重复叠加。
    let mut drops = Drops::new();
    let id = drops
        .spawn([2.5, 1.125, 2.5], [1.0, 0.0, 0.0], 1, 2, 0.0)
        .unwrap();
    let env = DropEnv::vacuum(FrameSample::stationary(0, [0.0, -20.0, 0.0]));
    struct Empty;
    impl mw_drops::Field for Empty {
        fn solid(&self, _: [Coord; 3]) -> bool {
            false
        }
        fn wet(&self, _: [Coord; 3]) -> bool {
            false
        }
        fn flow(&self, _: [Coord; 3]) -> [f32; 2] {
            [0.0; 2]
        }
    }
    drops.tick_with_env(0.1, &env, &Empty, &|_| 64);
    let d = drops.get(id).unwrap();
    assert!((d.vel[0] - 1.0).abs() < 1e-5);
    assert!((d.vel[1] + 2.0).abs() < 1e-5);
}
