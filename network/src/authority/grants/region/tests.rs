//! 区域视距窗口订阅与模拟距离上限的单元测试。

use super::*;

#[test]
fn region_round_trip_renews_only_expired_subscriptions() {
    let mut g = AuthorityGrants::new();
    g.set_view_radius([8, 4]);
    let id = PlayerId(1);
    let p = ChunkPos::new(0, 0, 0);
    g.regions
        .add(&["1", "read", "-32", "-4", "-8", "32", "4", "8"])
        .unwrap();
    let go = |x| g.track_position(id, [(x * mw_world::CHUNK_SIZE) as f32, 0., 0.]);
    go(0);
    let first = g.subscription(id, p).unwrap();
    go(8);
    assert_eq!(g.subscription(id, p), Some(first));
    go(9);
    assert_eq!(g.subscription(id, p), None);
    go(0);
    let returned = g.subscription(id, p).unwrap();
    assert!(returned > first);
    g.set_visible(id, p, false).unwrap();
    go(10);
    go(0);
    assert_eq!(g.subscription(id, p), None);
    let restored = g.set_visible(id, p, true).unwrap();
    assert_eq!(g.subscription(id, p), Some(restored));
    assert!(restored > returned);
    g.clear_position(id);
    assert_eq!(g.subscription(id, p), None);
    go(0);
    assert!(g.subscription(id, p).unwrap() > restored);
}

#[test]
fn sim_distance_cap_clamps_to_view_radius() {
    let mut g = AuthorityGrants::new();
    assert_eq!(g.view_radius(), DEFAULT_VIEW);
    assert_eq!(g.sim_distance(), DEFAULT_SIM_DISTANCE);
    g.set_sim_distance(20);
    assert_eq!(g.sim_distance(), DEFAULT_VIEW[0]);
    g.set_view_radius([6, 4]);
    assert_eq!(g.sim_distance(), 6);
    g.set_sim_distance(4);
    assert_eq!(g.sim_distance(), 4);
    g.set_view_radius([3, 2]);
    assert_eq!(g.sim_distance(), 3);
    g.set_sim_distance(0);
    assert_eq!(g.sim_distance(), 1);
}
