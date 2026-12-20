//! 服务端与客户端的串联测试（不经网络）：授权、分页、撤权、卸载、历史淘汰。

use super::codec::encode_request;
use super::tests_util::*;
use super::*;
use crate::sync::partition::{HistoryConfig, Op, StoreConfig};
use mw_world::ChunkPos;

#[test]
fn only_granted_chunks_are_visible_and_ungranted_look_absent() {
    let svc = service(PartitionConfig::default());
    svc.publish(&[spawn_op(A, 1, 10), spawn_op(B, 2, 20)]);
    svc.grant(P1, A);
    let mut c = client();
    let r = round(&svc, &mut c, &T1, &[A, B]);
    assert_eq!(r.no_access, vec![B]);
    assert_eq!(c.mirror().len(), 1);
    assert!(c.mirror().get(1).is_some() && c.mirror().get(2).is_none());
    // 不存在的区块与未授权的区块无法区分。
    let far = ChunkPos { x: 99, y: 0, z: 0 };
    let r2 = round(&svc, &mut c, &T1, &[far]);
    assert_eq!(r2.no_access, vec![far]);
    // 另一个玩家看不到 P1 的授权。
    let mut c2 = client();
    assert_eq!(round(&svc, &mut c2, &T2, &[A]).no_access, vec![A]);
}

#[test]
fn bad_ticket_is_denied_before_anything_is_decoded() {
    let svc = service(PartitionConfig::default());
    let req = encode_request(&[9; 32], 0, &[Item::new(A)]);
    assert!(svc.handle(&[9; 32], &req[36..]).is_err());
}

#[test]
fn snapshot_then_increments_converge_and_then_report_current() {
    let svc = service(PartitionConfig::default());
    svc.publish(&[spawn_op(A, 1, 10)]);
    svc.grant(P1, A);
    let mut c = client();
    drain(&svc, &mut c, &T1, &[A]);
    assert_eq!(c.mirror().get(1).unwrap().pose.pos_mm[0], 10);
    assert_eq!(round(&svc, &mut c, &T1, &[A]).current, vec![A]);
    svc.publish(&[
        Op::Move {
            chunk: A,
            res: 1,
            delta: moved(1, 99),
        },
        spawn_op(A, 2, 5),
    ]);
    svc.publish(&[Op::Remove {
        chunk: A,
        res: 1,
        id: 1,
    }]);
    drain(&svc, &mut c, &T1, &[A]);
    assert!(c.mirror().get(1).is_none());
    assert_eq!(c.mirror().get(2).unwrap().pose.pos_mm[0], 5);
}

#[test]
fn big_chunk_over_the_reply_budget_arrives_in_pages_while_the_world_changes() {
    let cfg = PartitionConfig {
        page_entities: 100,
        ..PartitionConfig::default()
    };
    let svc = service(cfg);
    let ops: Vec<Op> = (1..=450).map(|id| spawn_op(A, id, id as i32)).collect();
    svc.publish(&ops);
    svc.grant(P1, A);
    let mut c = client();
    let mut rounds = 0;
    loop {
        rounds += 1;
        // 世界在分页期间持续变化：快照版本固定，不会重启。
        svc.publish(&[Op::Move {
            chunk: A,
            res: 1,
            delta: moved(1, rounds),
        }]);
        let r = round(&svc, &mut c, &T1, &[A]);
        if r.more.is_empty() {
            break;
        }
        assert!(rounds < 20, "不收敛");
    }
    assert!(rounds >= 5, "每页 100 个，450 个至少 5 页");
    drain(&svc, &mut c, &T1, &[A]);
    assert_eq!(c.mirror().len(), 450);
    assert_eq!(
        c.mirror().get(1).unwrap().pose.pos_mm[0],
        rounds,
        "追上了分页期间的移动"
    );
}

#[test]
fn revocation_clears_the_client_and_regrant_forces_a_fresh_snapshot() {
    let svc = service(PartitionConfig::default());
    svc.publish(&[spawn_op(A, 1, 10)]);
    svc.grant(P1, A);
    let mut c = client();
    drain(&svc, &mut c, &T1, &[A]);
    assert_eq!(c.mirror().len(), 1);
    svc.revoke(P1, A);
    svc.publish(&[spawn_op(A, 2, 20)]); // 撤权期间发生的变化
    let r = round(&svc, &mut c, &T1, &[A]);
    assert_eq!(r.no_access, vec![A]);
    assert!(c.mirror().is_empty(), "清掉该区块全部实体");
    svc.grant(P1, A);
    drain(&svc, &mut c, &T1, &[A]);
    assert_eq!(c.mirror().len(), 2, "重新授权后通过完整快照拿到当前状态");
}

#[test]
fn revocation_in_the_middle_of_a_snapshot_stops_the_pages() {
    let cfg = PartitionConfig {
        page_entities: 2,
        ..PartitionConfig::default()
    };
    let svc = service(cfg);
    let ops: Vec<Op> = (1..=6).map(|id| spawn_op(A, id, 0)).collect();
    svc.publish(&ops);
    svc.grant(P1, A);
    let mut c = client();
    assert_eq!(round(&svc, &mut c, &T1, &[A]).more, vec![A]);
    svc.revoke(P1, A);
    assert_eq!(round(&svc, &mut c, &T1, &[A]).no_access, vec![A]);
    assert!(c.mirror().is_empty());
}

#[test]
fn many_chunks_share_the_reply_budget_and_deferred_ones_finish_later() {
    let cfg = PartitionConfig {
        page_entities: 4096,
        ..PartitionConfig::default()
    };
    let svc = service(cfg);
    let chunks: Vec<ChunkPos> = (0..40).map(|x| ChunkPos { x, y: 0, z: 0 }).collect();
    for (n, ch) in chunks.iter().enumerate() {
        let ops: Vec<Op> = (0..2000u64)
            .map(|k| spawn_op(*ch, n as u64 * 10_000 + k + 1, 0))
            .collect();
        svc.publish(&ops);
        svc.grant(P1, *ch);
    }
    let mut c = client();
    let first = round(&svc, &mut c, &T1, &chunks);
    // 40 × 2000 × 56 字节远超 4 MiB：一次装不下，剩下的 Deferred 或 Partial。
    assert!(!first.deferred.is_empty() || !first.more.is_empty());
    let mut guard = 0;
    while c.mirror().len() < 80_000 {
        round(&svc, &mut c, &T1, &chunks);
        guard += 1;
        assert!(guard < 200);
    }
    assert_eq!(c.mirror().len(), 80_000);
}

#[test]
fn unload_invalidates_streams_and_old_clients_get_a_fresh_snapshot() {
    let svc = service(PartitionConfig::default());
    svc.publish(&[spawn_op(A, 1, 1)]);
    svc.grant(P1, A);
    let mut c = client();
    drain(&svc, &mut c, &T1, &[A]);
    svc.unload(A);
    svc.publish(&[spawn_op(A, 5, 5)]);
    drain(&svc, &mut c, &T1, &[A]);
    assert!(c.mirror().get(5).is_some());
    assert!(c.mirror().get(1).is_none(), "新流代次下的快照是权威的");
}

#[test]
fn staging_budget_refusal_is_deferred_not_an_error() {
    let cfg = PartitionConfig {
        store: StoreConfig {
            per_player_bytes: 100,
            total_bytes: 100,
            ttl_ms: 1000,
            done_grace_ms: 1000,
        },
        page_entities: 5,
        ..PartitionConfig::default()
    };
    let svc = service(cfg);
    let ops: Vec<Op> = (1..=10).map(|id| spawn_op(A, id, 0)).collect();
    svc.publish(&ops);
    svc.grant(P1, A);
    let mut c = client();
    assert_eq!(round(&svc, &mut c, &T1, &[A]).deferred, vec![A]);
    assert!(c.mirror().is_empty());
}

#[test]
fn history_eviction_makes_a_lagging_client_resnapshot() {
    let cfg = PartitionConfig {
        history: HistoryConfig {
            frames_per_chunk: 4,
            total_bytes: usize::MAX,
        },
        ..PartitionConfig::default()
    };
    let svc = service(cfg);
    svc.publish(&[spawn_op(A, 1, 0)]);
    svc.grant(P1, A);
    let mut c = client();
    drain(&svc, &mut c, &T1, &[A]);
    for x in 1..20 {
        svc.publish(&[Op::Move {
            chunk: A,
            res: 1,
            delta: moved(1, x),
        }]);
    }
    drain(&svc, &mut c, &T1, &[A]);
    assert_eq!(c.mirror().get(1).unwrap().pose.pos_mm[0], 19);
}

#[test]
fn a_reply_for_other_chunks_is_rejected_and_leaves_state_untouched() {
    let svc = service(PartitionConfig::default());
    svc.publish(&[spawn_op(A, 1, 1)]);
    svc.grant(P1, A);
    let mut c = client();
    let req = c.request(&[A]);
    let raw = serve(&svc, &T1, &req, None);
    let wrong = c.request(&[B]);
    assert!(c.apply(&wrong, &raw).is_err());
    assert!(c.mirror().is_empty());
}
