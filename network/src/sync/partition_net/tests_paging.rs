//! 固定版本快照的首页重试、追赶和回收。

use super::tests_util::*;
use super::*;
use crate::sync::partition::StoreConfig;

fn first(svc: &PartitionService, req: &PartRequest, now: u64) -> (u64, u64) {
    let raw = serve(svc, &T1, req, Some(now));
    let reply = decode_reply(&raw, &[A]).unwrap();
    match reply.chunks[0].payload.as_ref().unwrap() {
        Payload::Snapshot {
            snapshot,
            rev,
            offset: 0,
            ..
        } => (*snapshot, *rev),
        other => panic!("不是首页：{other:?}"),
    }
}

#[test]
fn retry_during_motion_preserves_the_cursor_but_finished_data_can_be_replaced() {
    let svc = service(PartitionConfig {
        page_entities: 1,
        ..Default::default()
    });
    svc.grant(P1, A);
    svc.publish(&crowd(A, 1, 2));
    let mut c = client();
    let start = c.request(&[A]);
    c.apply(&start, &serve(&svc, &T1, &start, Some(0))).unwrap();
    let tail = c.request(&[A]);
    let id = tail.items[0].snapshot;
    assert_ne!(id, 0);
    svc.publish(&[move_op(A, 1, 88)]);
    assert_eq!(first(&svc, &start, 1), (id, 1));
    let r = c.apply(&tail, &serve(&svc, &T1, &tail, Some(2))).unwrap();
    assert_eq!(r.more, [A]);
    assert_eq!(c.mirror().len(), 2);
    assert_eq!(c.mirror().get(1).unwrap().pose.pos_mm[0], 0);
    let (fresh, rev) = first(&svc, &start, 3);
    assert_eq!(rev, 2);
    assert_ne!(fresh, id);
    assert_eq!(svc.staged().1, 1);
    assert_eq!(round(&svc, &mut c, &T1, &[A]).current, [A]);
    assert_eq!(c.mirror().get(1).unwrap().pose.pos_mm[0], 88);
}

#[test]
fn repeated_first_pages_do_not_extend_ttl_or_final_page_grace() {
    let svc = service(PartitionConfig {
        page_entities: 1,
        store: StoreConfig {
            ttl_ms: 100,
            done_grace_ms: 10,
            ..Default::default()
        },
        ..Default::default()
    });
    svc.grant(P1, A);
    svc.publish(&crowd(A, 1, 2));
    let mut c = client();
    let start = c.request(&[A]);
    let original = first(&svc, &start, 0);
    assert_eq!(first(&svc, &start, 99), original);
    c.apply(&start, &serve(&svc, &T1, &start, Some(101)))
        .unwrap();
    let tail = c.request(&[A]);
    let id = tail.items[0].snapshot;
    assert_ne!(id, original.0);
    c.apply(&tail, &serve(&svc, &T1, &tail, Some(102))).unwrap();
    assert_eq!(first(&svc, &start, 111), (id, 1));
    assert_eq!(svc.maintain_at(113), 1);
    assert_eq!(svc.staged(), (0, 0));
}
