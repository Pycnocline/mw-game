//! 阴影图重画时机的测试。
use super::shadow_cache::*;
use glam::{Mat4, Vec3};

fn fake_vp(eye: Vec3, sun: Vec3) -> Mat4 {
    Mat4::from_translation(eye) * Mat4::from_scale(Vec3::new(sun.x + 2.0, sun.y + 2.0, 1.0))
}

#[test]
fn inside_hysteresis_and_outside_range_changes_do_not_redraw() {
    let mut cache = ShadowCache::default();
    let eye0 = Vec3::new(8.0, 64.0, 8.0);
    let sun = Vec3::new(0.3, 0.9, 0.2).normalize();
    let (dirty0, vp0) = cache.update(true, false, eye0, sun, fake_vp);
    assert!(dirty0);
    assert_eq!(vp0, cache.cached_light_vp());

    // 滞回框内小幅移动（大于 0.0625 纹素但小于 1.0 格）不触发重绘。
    let eye_small = eye0 + Vec3::new(0.07, 0.0, 0.5);
    let (dirty1, vp1) = cache.update(true, false, eye_small, sun, fake_vp);
    assert!(!dirty1);
    assert_eq!(vp1, vp0, "Globals 矩阵必须继续匹配现有阴影图");

    // 范围外区块变更不触发重绘。
    cache.mark_chunk_changed([20, 4, 20]);
    let (dirty2, vp2) = cache.update(true, false, eye_small, sun, fake_vp);
    assert!(!dirty2);
    assert_eq!(vp2, vp0);

    // 太阳角度变化低于阈值不触发重绘。
    let tiny_sun = (sun + Vec3::new(0.001, 0.0, 0.0)).normalize();
    let (dirty3, vp3) = cache.update(true, false, eye_small, tiny_sun, fake_vp);
    assert!(!dirty3);
    assert_eq!(vp3, vp0);
}

#[test]
fn crossing_box_sun_angle_in_range_change_and_toggle_trigger_redraw() {
    let mut cache = ShadowCache::default();
    let eye0 = Vec3::new(8.0, 64.0, 8.0);
    let sun0 = Vec3::new(0.2, 0.95, 0.1).normalize();
    let (d0, vp0) = cache.update(true, false, eye0, sun0, fake_vp);
    assert!(d0);

    // 跨出滞回框立即重绘并更新矩阵。
    let eye1 = eye0 + Vec3::new(HYSTERESIS_BLOCKS + 0.1, 0.0, 0.0);
    let (d1, vp1) = cache.update(true, false, eye1, sun0, fake_vp);
    assert!(d1);
    assert_ne!(vp1, vp0);
    assert_eq!(vp1, cache.cached_light_vp());

    // 太阳角度超阈值立即重绘并更新矩阵。
    let sun1 = Vec3::new(0.45, 0.85, 0.1).normalize();
    let (d2, vp2) = cache.update(true, false, eye1, sun1, fake_vp);
    assert!(d2);
    assert_ne!(vp2, vp1);
    assert_eq!(vp2, cache.cached_light_vp());

    // 范围内区块变更立即重绘。
    cache.mark_chunk_changed([1, 4, 0]);
    let (d3, vp3) = cache.update(true, false, eye1, sun1, fake_vp);
    assert!(d3);
    assert_eq!(vp3, cache.cached_light_vp());

    // shadow_on 切换：关闭返回单位阵，再开启立即重绘并更新矩阵。
    let (d_off, vp_off) = cache.update(false, false, eye1, sun1, fake_vp);
    assert!(!d_off);
    assert_eq!(vp_off, Mat4::IDENTITY);
    let eye2 = eye1 + Vec3::new(0.1, 0.0, 0.0);
    let (d_on, vp_on) = cache.update(true, false, eye2, sun1, fake_vp);
    assert!(d_on);
    assert_eq!(vp_on, fake_vp(eye2, sun1));
    assert_eq!(vp_on, cache.cached_light_vp());
    assert_eq!(cache.redraws(), 5);
}

#[test]
fn the_far_map_waits_between_chunk_changes_but_never_drops_one() {
    let mut cache = ShadowCache::far();
    let (eye, sun) = (Vec3::new(8.0, 64.0, 8.0), Vec3::new(0.2, 0.95, 0.1));
    assert!(cache.update(true, false, eye, sun, fake_vp).0);
    // 每帧都有新区块：隔够帧数才重画一次。
    let mut frames = Vec::new();
    for frame in 1..=60 {
        cache.mark_chunk_changed([10, 4, 0]);
        if cache.update(true, false, eye, sun, fake_vp).0 {
            frames.push(frame);
        }
    }
    assert_eq!(frames, [21, 42]);
    // 最后一次变更不会漏掉。
    assert!((0..21).any(|_| cache.update(true, false, eye, sun, fake_vp).0));
    assert!(!(0..40).any(|_| cache.update(true, false, eye, sun, fake_vp).0));
    // 走几步不重画，走远了立刻重画。
    assert!(
        !cache
            .update(true, false, eye + Vec3::X * 7.0, sun, fake_vp)
            .0
    );
    assert!(
        cache
            .update(true, false, eye + Vec3::X * 9.0, sun, fake_vp)
            .0
    );
    cache.reset();
    assert!(
        cache
            .update(true, false, eye + Vec3::X * 9.0, sun, fake_vp)
            .0
    );
}

#[test]
fn the_far_map_yields_to_the_near_one_and_is_lazy_about_nearby_blocks() {
    let mut cache = ShadowCache::far();
    let (eye, sun) = (Vec3::new(8.0, 64.0, 8.0), Vec3::new(0.2, 0.95, 0.1));
    // 没有旧图时不让。
    assert!(cache.update(true, true, eye, sun, fake_vp).0);
    // 走远了要重画，另一层一直忙也只让三帧。
    let away = eye + Vec3::X * 9.0;
    let drawn: Vec<_> = (0..4)
        .map(|_| cache.update(true, true, away, sun, fake_vp).0)
        .collect();
    assert_eq!(drawn, [false, false, false, true]);
    // 脚边的方块变化晚很多帧才补，但不会丢。
    cache.mark_chunk_changed([1, 4, 0]);
    let first = (1..=400).find(|_| cache.update(true, false, away, sun, fake_vp).0);
    assert_eq!(first, Some(301));
}
