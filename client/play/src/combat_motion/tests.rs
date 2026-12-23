//! 受击变红曲线、过期清理与本地预测去重的单元测试。

use super::*;

#[test]
fn hurt_curve_holds_then_fades_linearly_to_zero() {
    assert_eq!(hurt_intensity(0), 1.0);
    assert_eq!(hurt_intensity(100), 1.0);
    assert_eq!(hurt_intensity(150), 1.0);
    let mid = hurt_intensity(225);
    assert!((mid - 0.5).abs() < 1e-4, "225 ms 应为 0.5，实际 {mid}");
    assert_eq!(hurt_intensity(300), 0.0);
    assert_eq!(hurt_intensity(350), 0.0);
}

#[test]
fn expired_hurt_entries_are_pruned_at_350ms() {
    let t0 = Instant::now();
    let mut motions = Motions::default();
    motions.record_hurt(7, Some([1.0, 2.0, 3.0]), false, t0);
    assert_eq!(motions.hurt_entry_count(), 1);
    assert_eq!(motions.hurt_at(7, t0 + Duration::from_millis(100)), 1.0);
    let mid = motions.hurt_at(7, t0 + Duration::from_millis(225));
    assert!((mid - 0.5).abs() < 0.02, "mid={mid}");
    assert_eq!(motions.hurt_at(7, t0 + Duration::from_millis(350)), 0.0);

    motions.prune_at(t0 + Duration::from_millis(350));
    assert_eq!(motions.hurt_entry_count(), 0, "350 ms 后条目必须被清理");
}

#[test]
fn predicted_hit_dedups_matching_server_hurt_seq_but_not_extra_hits() {
    let t0 = Instant::now();
    let mut motions = Motions::default();
    motions.record_hurt(9, Some([0.0, 1.0, 0.0]), true, t0);
    assert_eq!(motions.hurt_events.len(), 1);

    let t1 = t0 + Duration::from_millis(80);
    // 服务端确认了本地那 1 下：不重复叠加、不重复推事件。
    motions.on_remote_hurt_delta(9, 1, Some([0.0, 1.0, 0.0]), t1);
    assert_eq!(motions.hurt_events.len(), 1);
    assert_eq!(motions.hurt[&9].started_at, t0);

    // 另一名玩家或爆炸再来 1 下：立即重新触发并推入新事件。
    let t2 = t0 + Duration::from_millis(120);
    motions.on_remote_hurt_delta(9, 1, Some([0.0, 1.0, 0.0]), t2);
    assert_eq!(motions.hurt_events.len(), 2);
    assert_eq!(motions.hurt[&9].started_at, t2);
    assert!(!motions.hurt_events[1].predicted);

    // 同一帧本地预测 + 额外爆炸（delta = 2）：只抵扣 1 下，仍触发 1 次。
    let t3 = t0 + Duration::from_millis(140);
    motions.record_hurt(9, Some([0.0, 1.0, 0.0]), true, t3);
    let t4 = t0 + Duration::from_millis(160);
    motions.on_remote_hurt_delta(9, 2, Some([0.0, 1.0, 0.0]), t4);
    assert_eq!(motions.hurt_events.len(), 4);
    assert_eq!(motions.hurt[&9].started_at, t4);
}
