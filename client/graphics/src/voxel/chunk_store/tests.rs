//! 可见判定与阴影置脏的测试。
use super::*;
use glam::{Mat4, Vec3};

fn test_frustum() -> Frustum {
    let proj = Mat4::perspective_rh(70f32.to_radians(), 16.0 / 9.0, 0.1, 200.0);
    let view = Mat4::look_to_rh(Vec3::new(0.0, 8.0, 0.0), Vec3::Z, Vec3::Y);
    Frustum::from_view_proj(proj * view)
}

fn linear_reference(drawn: &[[i32; 3]], targets: &[[i32; 3]], frustum: &Frustum) -> bool {
    targets.iter().all(|key| {
        let o = key.map(|v| (v * 16) as f32);
        !frustum.intersects_aabb(o, o.map(|v| v + 16.)) || drawn.contains(key)
    })
}

#[test]
fn all_drawn_or_culled_matches_linear_reference() {
    let frustum = test_frustum();
    let mut drawn_vec = Vec::new();
    for z in 1..6 {
        for x in -2..=2 {
            drawn_vec.push([x, 0, z]);
        }
    }
    let drawn_set: HashSet<_> = drawn_vec.iter().copied().collect();

    // 目标全部已绘或位于视锥背后。
    let ok_targets: Vec<[i32; 3]> = drawn_vec
        .iter()
        .copied()
        .chain([[0, 0, -5], [10, 0, -10]])
        .collect();
    assert_eq!(
        all_drawn_or_culled_in(&drawn_set, &ok_targets, &frustum),
        linear_reference(&drawn_vec, &ok_targets, &frustum)
    );
    assert!(all_drawn_or_culled_in(&drawn_set, &ok_targets, &frustum));

    // 视锥内缺少一个区块。
    let mut missing = ok_targets.clone();
    missing.push([0, 0, 7]);
    assert_eq!(
        all_drawn_or_culled_in(&drawn_set, &missing, &frustum),
        linear_reference(&drawn_vec, &missing, &frustum)
    );
    assert!(!all_drawn_or_culled_in(&drawn_set, &missing, &frustum));

    // 空目标集。
    assert_eq!(
        all_drawn_or_culled_in(&drawn_set, &[], &frustum),
        linear_reference(&drawn_vec, &[], &frustum)
    );
    assert!(all_drawn_or_culled_in(&drawn_set, &[], &frustum));
}

#[test]
fn upload_remove_clear_wiring_invalidates_shadow_cache() {
    let mut cache = ShadowCache::default();
    let eye = Vec3::new(8.0, 64.0, 8.0);
    let sun = Vec3::new(0.2, 0.95, 0.1).normalize();
    let vp = |e: Vec3, _s: Vec3| Mat4::from_translation(e);

    assert!(cache.update(true, false, eye, sun, vp).0);
    assert_eq!(cache.redraws(), 1);

    // 范围外上传不置脏。
    apply_shadow_invalidation(&mut cache, ChunkChange::Uploaded([20, 4, 20]));
    assert!(!cache.update(true, false, eye, sun, vp).0);
    assert_eq!(cache.redraws(), 1);

    // 范围内上传触发置脏重绘。
    apply_shadow_invalidation(&mut cache, ChunkChange::Uploaded([1, 4, 0]));
    assert!(cache.update(true, false, eye, sun, vp).0);
    assert_eq!(cache.redraws(), 2);

    // 范围内移除触发置脏重绘。
    apply_shadow_invalidation(&mut cache, ChunkChange::Removed([1, 4, 0]));
    assert!(cache.update(true, false, eye, sun, vp).0);
    assert_eq!(cache.redraws(), 3);

    // clear() 全量置脏重绘。
    apply_shadow_invalidation(&mut cache, ChunkChange::Cleared);
    assert!(cache.update(true, false, eye, sun, vp).0);
    assert_eq!(cache.redraws(), 4);
}
