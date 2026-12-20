//! 复审边界用例：总预算、暂存配额、迟到回复、超大帧、快照落后、名称表。

use super::tests_util::*;
use super::*;
use crate::sync::partition::{Op, StoreConfig};
use mw_world::ChunkPos;

fn at(x: i32) -> ChunkPos {
    ChunkPos { x, y: 0, z: 0 }
}

#[test]
fn later_records_never_push_the_reply_over_the_budget() {
    let svc = service(PartitionConfig::default());
    let big: Vec<ChunkPos> = (1..=19).map(at).collect();
    for ch in &big {
        svc.publish(&crowd(*ch, ch.x as u64 * 10_000, 4096));
        svc.grant(P1, *ch);
    }
    svc.grant(P1, at(0));
    let mut c = client();
    // 先让空区块追平，之后它在请求里排最后，只需要一条很小的 Current。
    round(&svc, &mut c, &T1, &[at(0)]);
    let mut all = big.clone();
    all.push(at(0));
    for _ in 0..60 {
        let r = round(&svc, &mut c, &T1, &all); // round 内断言总量不超预算
        if r.more.is_empty() && r.deferred.is_empty() {
            assert_eq!(c.mirror().len(), 19 * 4096);
            return;
        }
    }
    panic!("没有收敛");
}

#[test]
fn abandoned_and_finished_snapshots_release_the_staging_budget() {
    let cfg = PartitionConfig {
        page_entities: 10,
        store: StoreConfig {
            per_player_bytes: 3000,
            total_bytes: 3000,
            ttl_ms: 1000,
            done_grace_ms: 200,
        },
        ..PartitionConfig::default()
    };
    let svc = service(cfg);
    for ch in [A, B] {
        svc.publish(&crowd(ch, ch.x as u64 * 100 + 1, 20));
        svc.grant(P1, ch);
    }
    let mut c = client();
    // A 取了第一页就放弃；预算被占住时 B 被推迟。
    let ra = c.request(&[A]);
    c.apply(&ra, &serve(&svc, &T1, &ra, Some(0))).unwrap();
    assert_eq!(svc.staged().1, 1);
    let rb = c.request(&[B]);
    let r = c.apply(&rb, &serve(&svc, &T1, &rb, Some(10))).unwrap();
    assert_eq!(r.deferred, vec![B], "预算被未完成的 A 占着");
    // 超过期限后请求路径顺带清理，B 得以开始。
    let rb = c.request(&[B]);
    let r = c.apply(&rb, &serve(&svc, &T1, &rb, Some(1500))).unwrap();
    assert_eq!(r.more, vec![B]);
    assert_eq!(svc.staged().1, 1, "只剩 B 的快照");
    // B 取完最后一页后只保留很短的宽限期，随后释放。
    let rb = c.request(&[B]);
    c.apply(&rb, &serve(&svc, &T1, &rb, Some(1600))).unwrap();
    assert_eq!(svc.maintain_at(1700), 0);
    assert_eq!(svc.maintain_at(2000), 1);
    assert_eq!(svc.staged().1, 0);
}

#[test]
fn a_late_first_reply_cannot_bring_back_a_revoked_chunk() {
    let svc = service(PartitionConfig::default());
    svc.publish(&[spawn_op(A, 1, 10)]);
    svc.grant(P1, A);
    let mut c = client();
    let r1 = c.request(&[A]);
    let late = serve(&svc, &T1, &r1, None); // 在路上耽搁
    svc.revoke(P1, A);
    let r2 = c.request(&[A]);
    let now = serve(&svc, &T1, &r2, None);
    assert_eq!(c.apply(&r2, &now).unwrap().no_access, vec![A]);
    let r = c.apply(&r1, &late).unwrap();
    assert!(r.current.is_empty() && r.more.is_empty(), "旧回复被丢弃");
    assert!(c.mirror().is_empty(), "撤权后的区块不会重新出现");
}

#[test]
fn a_late_page_of_an_old_snapshot_cannot_mix_into_a_new_one() {
    let cfg = PartitionConfig {
        page_entities: 2,
        ..PartitionConfig::default()
    };
    let svc = service(cfg);
    svc.publish(&crowd(A, 1, 6));
    svc.grant(P1, A);
    let mut c = client();
    let r1 = c.request(&[A]);
    c.apply(&r1, &serve(&svc, &T1, &r1, None)).unwrap();
    let r2 = c.request(&[A]);
    let late = serve(&svc, &T1, &r2, None); // 第二页滞留
    svc.revoke(P1, A);
    svc.publish(&[Op::Remove {
        chunk: A,
        res: 1,
        id: 1,
    }]);
    svc.grant(P1, A);
    // 客户端手里还是旧订阅代次：先得到 NoAccess 并清理，再重新开始新的快照。
    let r3 = c.request(&[A]);
    assert_eq!(
        c.apply(&r3, &serve(&svc, &T1, &r3, None))
            .unwrap()
            .no_access,
        vec![A]
    );
    let r4 = c.request(&[A]);
    assert_eq!(
        c.apply(&r4, &serve(&svc, &T1, &r4, None)).unwrap().more,
        vec![A]
    );
    c.apply(&r2, &late).unwrap(); // 旧快照的滞留页
    drain(&svc, &mut c, &T1, &[A]);
    assert_eq!(c.mirror().len(), 5, "以新快照为准，已删除的 1 号不会回来");
    assert!(c.mirror().get(1).is_none());
}

#[test]
fn a_stale_continuation_does_not_destroy_a_regranted_snapshot() {
    let cfg = PartitionConfig {
        page_entities: 2,
        ..PartitionConfig::default()
    };
    let svc = service(cfg);
    svc.publish(&crowd(A, 1, 6));
    svc.grant(P1, A);
    let mut old = client();
    let r = old.request(&[A]);
    old.apply(&r, &serve(&svc, &T1, &r, None)).unwrap();
    svc.revoke(P1, A);
    svc.grant(P1, A);
    let mut fresh = client();
    let r = fresh.request(&[A]);
    fresh.apply(&r, &serve(&svc, &T1, &r, None)).unwrap();
    assert_eq!(svc.staged().1, 1);
    // 旧客户端带着过期的订阅代次继续：得到 NoAccess，且不动新快照。
    let stale = old.request(&[A]);
    let raw = serve(&svc, &T1, &stale, None);
    assert_eq!(old.apply(&stale, &raw).unwrap().no_access, vec![A]);
    assert_eq!(svc.staged().1, 1, "新快照还在");
    drain(&svc, &mut fresh, &T1, &[A]);
    assert_eq!(fresh.mirror().len(), 6);
}

#[test]
fn one_batch_over_the_frame_limit_falls_back_to_a_snapshot() {
    let svc = service(PartitionConfig::default());
    svc.publish(&[spawn_op(A, 1, 0)]);
    svc.grant(P1, A);
    let mut c = client();
    drain(&svc, &mut c, &T1, &[A]);
    svc.publish(&crowd(A, 10, 20_000)); // 编码后超过 1 MiB 的单帧
    drain(&svc, &mut c, &T1, &[A]);
    assert_eq!(c.mirror().len(), 20_001);
}

#[test]
fn an_oversize_frame_in_a_later_chunk_does_not_starve_it() {
    let svc = service(PartitionConfig::default());
    svc.publish(&[spawn_op(A, 1, 0), spawn_op(B, 2, 0)]);
    svc.grant(P1, A);
    svc.grant(P1, B);
    let mut c = client();
    drain(&svc, &mut c, &T1, &[A, B]);
    svc.publish(&crowd(B, 100, 74_000));
    drain(&svc, &mut c, &T1, &[A, B]);
    assert_eq!(c.mirror().len(), 74_002);
}

#[test]
fn a_snapshot_that_ends_behind_the_head_is_not_reported_current() {
    let cfg = PartitionConfig {
        page_entities: 2,
        ..PartitionConfig::default()
    };
    let svc = service(cfg);
    svc.publish(&crowd(A, 1, 6));
    svc.grant(P1, A);
    let mut c = client();
    let mut x = 0;
    loop {
        x += 1;
        svc.publish(&[move_op(A, 1, x)]); // 分页期间世界持续变化
        let r = round(&svc, &mut c, &T1, &[A]);
        if r.more.is_empty() && r.deferred.is_empty() {
            break;
        }
        assert!(x < 30, "只按返回的提示继续，必须收敛");
    }
    assert_eq!(c.mirror().get(1).unwrap().pose.pos_mm[0], x);
    assert_eq!(round(&svc, &mut c, &T1, &[A]).current, vec![A]);
}

#[test]
fn request_limits_are_explicit_on_both_ends() {
    let svc = service(PartitionConfig {
        max_chunks: 128,
        ..PartitionConfig::default()
    });
    let mut c = client();
    let many: Vec<ChunkPos> = (0..128).map(at).collect();
    let r = c.request(&many);
    let raw = serve(&svc, &T1, &r, None);
    assert_eq!(c.apply(&r, &raw).unwrap().no_access.len(), 128);
    // 服务端按配置的上限拒绝过大的请求。
    let cfg = PartitionConfig {
        max_chunks: 4,
        ..PartitionConfig::default()
    };
    let small = service(cfg);
    let r = client().request(&many[..5]);
    let bytes = super::codec::encode_request(&T1, r.have_table, &r.items);
    assert!(small.handle(&T1, &bytes[36..]).is_err());
}

#[test]
fn kind_slots_are_remapped_through_the_shipped_name_table() {
    let svc = service_with(PartitionConfig::default(), &["base:zeta", "base:alpha"]);
    svc.publish(&[spawn_op(A, 1, 0)]); // 服务端槽 0 = zeta
    svc.grant(P1, A);
    let mut c = client_with(&["base:alpha", "base:zeta"]);
    drain(&svc, &mut c, &T1, &[A]);
    assert_eq!(c.table_len(), 2);
    assert_eq!(c.local_kind(0), Some(1), "zeta 在本地是 1 号");
    assert_eq!(c.local_kind(1), Some(0));
    assert_eq!(c.local_kind(9), None);
    // 本地缺少的种类映射不出来，但整体仍然收敛。
    let mut poor = client_with(&["base:alpha"]);
    drain(&svc, &mut poor, &T1, &[A]);
    assert_eq!(poor.local_kind(0), None);
    assert_eq!(poor.local_kind(1), Some(0));
}
