//! 客户端发出请求、服务端处理请求和客户端应用回复是三种独立的顺序。

use super::tests_util::*;
use super::*;

fn overlapping_first_requests(denial_first: bool) {
    let svc = service(PartitionConfig::default());
    svc.grant(P1, A);
    svc.publish(&[spawn_op(A, 1, 2)]);
    let mut c = client();
    let q1 = c.request(&[A]);
    let q2 = c.request(&[A]);
    // 两个首包都不知道订阅代次。后发的 q2 先到达服务端，读到撤权前的状态。
    let visible = serve(&svc, &T1, &q2, None);
    svc.revoke(P1, A);
    let denied = serve(&svc, &T1, &q1, None);
    if denial_first {
        assert_eq!(c.apply(&q1, &denied).unwrap().no_access, [A]);
        assert!(c.apply(&q2, &visible).unwrap().current.is_empty());
    } else {
        assert_eq!(c.apply(&q2, &visible).unwrap().current, [A]);
        assert_eq!(c.mirror().len(), 1);
        assert_eq!(c.apply(&q1, &denied).unwrap().no_access, [A]);
    }
    assert!(c.mirror().is_empty());
    assert!(c.mirror().synced(A).is_none());
}

#[test]
fn an_older_snapshot_cannot_restore_a_revoked_chunk() {
    overlapping_first_requests(true);
}

#[test]
fn a_later_revocation_still_clears_the_first_snapshot() {
    overlapping_first_requests(false);
}

#[test]
fn an_old_snapshot_cannot_rewind_motion_or_hide_another_chunk() {
    let svc = service(PartitionConfig::default());
    svc.grant(P1, A);
    svc.grant(P1, B);
    svc.publish(&[spawn_op(A, 1, 2), spawn_op(B, 2, 9)]);
    let mut c = client();
    let q1 = c.request(&[A]);
    let q2 = c.request(&[A, B]);
    let old = serve(&svc, &T1, &q2, None);
    svc.publish(&[move_op(A, 1, 88)]);
    let fresh = serve(&svc, &T1, &q1, None);
    assert_eq!(c.apply(&q1, &fresh).unwrap().current, [A]);
    assert_eq!(c.mirror().synced(A).unwrap().rev, 2);
    assert_eq!(c.apply(&q2, &old).unwrap().current, [B]);
    assert_eq!(c.mirror().synced(A).unwrap().rev, 2);
    assert_eq!(c.mirror().get(1).unwrap().pose.pos_mm[0], 88);
    assert_eq!(c.mirror().get(2).unwrap().pose.pos_mm[0], 9);
}

#[test]
fn an_old_subscription_denial_cannot_clear_or_mask_the_new_subscription() {
    let svc = service(PartitionConfig::default());
    svc.grant(P1, A);
    svc.publish(&[spawn_op(A, 1, 2)]);
    let mut c = client();
    round(&svc, &mut c, &T1, &[A]);
    let stale = c.request(&[A]);
    svc.revoke(P1, A);
    assert_eq!(round(&svc, &mut c, &T1, &[A]).no_access, [A]);
    let epoch = svc.grant(P1, A);
    assert_eq!(round(&svc, &mut c, &T1, &[A]).current, [A]);
    svc.publish(&[move_op(A, 1, 88)]);
    let fresh = c.request(&[A]);
    let update = serve(&svc, &T1, &fresh, None);
    // 服务端最后处理的是旧订阅的请求，拒绝结果只能影响旧订阅。
    let denied = serve(&svc, &T1, &stale, None);
    assert!(c.apply(&stale, &denied).unwrap().no_access.is_empty());
    assert_eq!(c.mirror().synced(A).unwrap().sub_epoch, epoch);
    assert_eq!(c.mirror().get(1).unwrap().pose.pos_mm[0], 2);
    assert_eq!(c.apply(&fresh, &update).unwrap().current, [A]);
    assert_eq!(c.mirror().get(1).unwrap().pose.pos_mm[0], 88);
}

#[test]
fn duplicate_initial_requests_keep_the_active_snapshot_handle() {
    let svc = service(PartitionConfig {
        page_entities: 1,
        ..PartitionConfig::default()
    });
    svc.grant(P1, A);
    svc.publish(&crowd(A, 1, 2));
    let mut c = client();
    let q1 = c.request(&[A]);
    let q2 = c.request(&[A]);
    let first = serve(&svc, &T1, &q2, None);
    assert_eq!(c.apply(&q2, &first).unwrap().more, [A]);
    let tail = c.request(&[A]);
    let repeated = serve(&svc, &T1, &q1, None);
    c.apply(&q1, &repeated).unwrap();
    assert_eq!(svc.staged().1, 1);
    assert!(c.mirror().is_empty());
    let last = serve(&svc, &T1, &tail, None);
    assert_eq!(c.apply(&tail, &last).unwrap().current, [A]);
    assert_eq!(c.mirror().len(), 2);
}

#[test]
fn concurrent_incremental_replies_apply_the_shared_prefix_once() {
    let svc = service(PartitionConfig::default());
    svc.grant(P1, A);
    svc.publish(&[spawn_op(A, 1, 2)]);
    let mut c = client();
    round(&svc, &mut c, &T1, &[A]);
    let first = c.request(&[A]);
    let second = c.request(&[A]);
    svc.publish(&[move_op(A, 1, 10)]);
    let shorter = serve(&svc, &T1, &second, None);
    svc.publish(&[move_op(A, 1, 88)]);
    let longer = serve(&svc, &T1, &first, None);
    assert_eq!(c.apply(&second, &shorter).unwrap().current, [A]);
    assert_eq!(c.apply(&first, &longer).unwrap().current, [A]);
    assert_eq!(c.mirror().synced(A).unwrap().rev, 3);
    assert_eq!(c.mirror().get(1).unwrap().pose.pos_mm[0], 88);
    assert_eq!(c.apply(&first, &longer).unwrap(), PartReport::default());
}

#[test]
fn new_subscription_can_arrive_before_the_old_denial() {
    let svc = service(PartitionConfig {
        page_entities: 1,
        ..Default::default()
    });
    svc.grant(P1, A);
    svc.publish(&[spawn_op(A, 1, 2)]);
    let mut c = client();
    let delayed_request = c.request(&[A]);
    round(&svc, &mut c, &T1, &[A]);
    let previous = c.request(&[A]);
    svc.revoke(P1, A);
    let denied = serve(&svc, &T1, &previous, None);
    let epoch = svc.grant(P1, A);
    svc.publish(&[spawn_op(A, 2, 8)]);
    let first = serve(&svc, &T1, &delayed_request, None);
    assert_eq!(c.apply(&delayed_request, &first).unwrap().more, [A]);
    assert!(c.mirror().is_empty(), "新授权不能沿用旧数据");
    assert_eq!(c.apply(&previous, &denied).unwrap(), PartReport::default());
    assert_eq!(round(&svc, &mut c, &T1, &[A]).current, [A]);
    assert_eq!(c.mirror().synced(A).unwrap().sub_epoch, epoch);
    assert_eq!(c.mirror().len(), 2);
}

#[test]
fn replies_sent_before_leaving_are_dropped_after_reentry() {
    let svc = service(PartitionConfig::default());
    svc.grant(P1, A);
    svc.publish(&[spawn_op(A, 1, 2)]);
    let mut c = client();
    let before = c.request(&[A]);
    let old = serve(&svc, &T1, &before, None);
    c.leave(A);
    // 离开后、重新请求前到达的旧回复不能让区块重现。
    assert!(c.apply(&before, &old).unwrap().current.is_empty());
    assert!(c.mirror().is_empty());
    let again = c.request(&[A]);
    // 重新进入后，离开前发出的请求仍被丢弃，新请求正常安装。
    assert!(c.apply(&before, &old).unwrap().current.is_empty());
    assert!(c.mirror().is_empty());
    let fresh = serve(&svc, &T1, &again, None);
    assert_eq!(c.apply(&again, &fresh).unwrap().current, [A]);
    assert_eq!(c.mirror().len(), 1);
}
