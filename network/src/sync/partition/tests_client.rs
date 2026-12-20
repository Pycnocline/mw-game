//! 客户端快照暂存、原子安装与撤权清理测试。

use super::tests::{moved, spawn};
use super::tests_sync::{ents, ev, ver};
use super::*;
use mw_session::PlayerId;
use mw_wire::WireActorDelta as D;
use mw_world::ChunkPos;

const A: ChunkPos = ChunkPos { x: 0, y: 0, z: 0 };
const P1: PlayerId = PlayerId(1);

/// 把整份快照按页喂给客户端并安装。
pub(super) fn deliver(
    store: &mut SnapshotStore,
    m: &mut Mirror,
    id: SnapshotId,
    player: PlayerId,
    chunk: ChunkPos,
    sub: u64,
    per_page: usize,
) -> usize {
    let mut offset = 0;
    let mut pages = 0;
    let mut last;
    loop {
        match store.page(id, player, chunk, sub, offset, per_page, 0) {
            PageResult::Page {
                entities,
                next,
                version,
            } => {
                let key = SnapKey {
                    sub_epoch: sub,
                    stream_epoch: version.stream_epoch,
                    rev: version.rev,
                    snapshot: id.0,
                };
                if offset == 0 {
                    assert!(m.begin_snapshot(chunk, key));
                }
                assert_eq!(m.stage_page(chunk, key, offset, &entities), Stage::Ok);
                last = key;
                pages += 1;
                match next {
                    Some(n) => offset = n,
                    None => break,
                }
            }
            other => panic!("{other:?}"),
        }
    }
    assert!(m.install_snapshot(chunk, last));
    pages
}

/// 测试里手工拼的快照身份。
fn key(sub: u64, rev: u64) -> SnapKey {
    SnapKey {
        sub_epoch: sub,
        stream_epoch: 7,
        rev,
        snapshot: 0,
    }
}

#[test]
fn big_chunk_snapshot_arrives_in_pages_and_keeps_residency_for_later_events() {
    let mut store = SnapshotStore::new(StoreConfig::default());
    let id = store.begin(P1, A, 1, ver(10), ents(A, 10), 0).unwrap();
    let mut m = Mirror::new();
    let pages = deliver(&mut store, &mut m, id, P1, A, 1, 3);
    assert_eq!(pages, 4);
    assert_eq!(m.len(), 10);
    assert_eq!(
        m.synced(A),
        Some(Synced {
            sub_epoch: 1,
            stream_epoch: 7,
            rev: 10
        })
    );
    // 快照保留了驻留号与序号：之后的 Moved、Removed 能匹配。
    assert!(m.apply_frame(A, 1, 7, 11, &[ev(A, 20, 4, moved(4, 99))]));
    assert_eq!(m.get(4).unwrap().pose.pos_mm[0], 99);
    assert!(m.apply_frame(A, 1, 7, 12, &[ev(A, 21, 5, D::Removed { id: 5 })]));
    assert!(m.get(5).is_none());
    assert_eq!(m.synced(A).unwrap().rev, 12);
}

#[test]
fn snapshot_version_is_fixed_while_the_world_keeps_changing() {
    // 持续变化的区块：分页期间世界已经前进，但各页读的是同一个版本，不会因修订号变化而重启。
    let mut store = SnapshotStore::new(StoreConfig::default());
    let id = store.begin(P1, A, 1, ver(10), ents(A, 9), 0).unwrap();
    let mut m = Mirror::new();
    let mut h = History::new(HistoryConfig::default());
    for x in 0..50 {
        h.publish(&[Op::Spawn {
            chunk: A,
            delta: spawn(1000 + x, 0),
        }]);
    }
    let pages = deliver(&mut store, &mut m, id, P1, A, 1, 2);
    assert_eq!(pages, 5);
    assert_eq!(m.synced(A).unwrap().rev, 10, "从快照版本之后接增量");
    assert_eq!(store.stats().restarts, 0);
}

#[test]
fn partial_snapshot_leaves_old_state_untouched_until_installed() {
    let mut store = SnapshotStore::new(StoreConfig::default());
    let mut m = Mirror::new();
    m.apply(&ev(A, 1, 1, spawn(77, 5)));
    let id = store.begin(P1, A, 1, ver(3), ents(A, 4), 0).unwrap();
    let PageResult::Page { entities, .. } = store.page(id, P1, A, 1, 0, 2, 0) else {
        panic!()
    };
    assert!(m.begin_snapshot(A, key(1, 3)));
    assert_eq!(m.stage_page(A, key(1, 3), 0, &entities), Stage::Ok);
    assert!(m.get(77).is_some(), "没收齐前旧实体还在");
    assert_eq!(m.len(), 1);
    m.abandon_snapshot(A);
    assert!(!m.install_snapshot(A, key(1, 3)), "没有暂存区就不能安装");
    assert!(m.get(77).is_some());
    // 收齐后一次替换：旧实体不在快照里，被清掉。
    let id2 = store.begin(P1, A, 1, ver(3), ents(A, 4), 0).unwrap();
    deliver(&mut store, &mut m, id2, P1, A, 1, 2);
    assert!(m.get(77).is_none());
    assert_eq!(m.len(), 4);
}

#[test]
fn duplicate_page_is_idempotent_and_a_missing_page_is_a_gap() {
    let mut m = Mirror::new();
    let all = ents(A, 6);
    assert!(m.begin_snapshot(A, key(1, 1)));
    assert_eq!(m.stage_page(A, key(1, 1), 0, &all[0..3]), Stage::Ok);
    assert_eq!(
        m.stage_page(A, key(1, 1), 0, &all[0..3]),
        Stage::Ok,
        "重复页"
    );
    assert_eq!(
        m.stage_page(A, key(1, 1), 2, &all[2..5]),
        Stage::Ok,
        "重叠页只补新的"
    );
    assert_eq!(
        m.stage_page(A, key(1, 1), 9, &all[5..6]),
        Stage::Gap,
        "漏页"
    );
    assert!(!m.install_snapshot(A, key(1, 1)), "漏页后暂存已丢弃");
}

#[test]
fn snapshot_expires_and_restart_is_reported_only_then() {
    let cfg = StoreConfig {
        ttl_ms: 100,
        ..StoreConfig::default()
    };
    let mut store = SnapshotStore::new(cfg);
    let id = store.begin(P1, A, 1, ver(1), ents(A, 4), 0).unwrap();
    assert!(matches!(
        store.page(id, P1, A, 1, 0, 2, 100),
        PageResult::Page { .. }
    ));
    assert_eq!(store.page(id, P1, A, 1, 2, 2, 101), PageResult::Restart);
    assert_eq!(store.stats().staged, 0);
    assert_eq!(store.stats().restarts, 1);
    let id2 = store.begin(P1, A, 1, ver(1), ents(A, 4), 0).unwrap();
    assert_eq!(store.expire(500), 1);
    assert_eq!(store.page(id2, P1, A, 1, 0, 2, 0), PageResult::Restart);
}

#[test]
fn stream_epoch_change_invalidates_staged_snapshots() {
    let mut store = SnapshotStore::new(StoreConfig::default());
    let id = store.begin(P1, A, 1, ver(1), ents(A, 4), 0).unwrap();
    store.drop_chunk(A);
    assert_eq!(store.page(id, P1, A, 1, 0, 2, 0), PageResult::Restart);
}

#[test]
fn revocation_mid_snapshot_late_pages_never_bring_entities_back() {
    // T1 请求快照；T2 撤权；T3 NoAccess 清空；T4 旧快照迟到。
    let mut subs = Subscriptions::new();
    let mut store = SnapshotStore::new(StoreConfig::default());
    let mut m = Mirror::new();
    let sub = subs.grant(P1, A);
    let id = store.begin(P1, A, sub, ver(5), ents(A, 6), 0).unwrap();
    let PageResult::Page {
        entities: first, ..
    } = store.page(id, P1, A, sub, 0, 3, 0)
    else {
        panic!()
    };
    assert!(m.begin_snapshot(A, key(sub, 5)));
    m.stage_page(A, key(sub, 5), 0, &first);
    subs.revoke(P1, A);
    store.drop_player_chunk(P1, A);
    // 续页每次都先重新鉴权：旧代次得到 NoAccess。
    assert_eq!(subs.authorize(P1, A, sub), Access::NoAccess);
    m.no_access(A, sub);
    assert!(m.is_empty());
    // 迟到的旧快照页与旧增量都被丢弃。
    assert_eq!(m.stage_page(A, key(sub, 5), 3, &first), Stage::Dropped);
    assert!(!m.begin_snapshot(A, key(sub, 5)));
    assert!(!m.install_snapshot(A, key(sub, 5)));
    assert!(!m.apply_frame(A, sub, 7, 6, &[ev(A, 9, 1, spawn(1, 0))]));
    assert!(m.is_empty() && m.synced(A).is_none());
    assert_eq!(store.page(id, P1, A, sub, 3, 3, 0), PageResult::Restart);
}

#[test]
fn regrant_forces_a_fresh_snapshot_and_skips_history_while_revoked() {
    let mut subs = Subscriptions::new();
    let mut store = SnapshotStore::new(StoreConfig::default());
    let mut m = Mirror::new();
    let s1 = subs.grant(P1, A);
    let id = store.begin(P1, A, s1, ver(5), ents(A, 3), 0).unwrap();
    deliver(&mut store, &mut m, id, P1, A, s1, 8);
    subs.revoke(P1, A);
    m.no_access(A, s1);
    // 撤权期间区块的增量没有发给这个客户端；重新授权得到新代次。
    let s2 = subs.grant(P1, A);
    assert!(s2 > s1);
    assert!(!m.apply_frame(A, s2, 7, 6, &[]), "没有快照就不能直接接增量");
    let id2 = store.begin(P1, A, s2, ver(40), ents(A, 2), 0).unwrap();
    deliver(&mut store, &mut m, id2, P1, A, s2, 8);
    assert_eq!(m.len(), 2);
    assert_eq!(
        m.synced(A).unwrap(),
        Synced {
            sub_epoch: s2,
            stream_epoch: 7,
            rev: 40
        }
    );
}
