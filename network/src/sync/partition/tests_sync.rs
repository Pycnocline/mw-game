//! 订阅代次、固定版本快照与客户端撤权清理测试。

use super::*;
use mw_session::PlayerId;
use mw_wire::WireActorDelta as D;
use mw_world::ChunkPos;

const A: ChunkPos = ChunkPos { x: 0, y: 0, z: 0 };
const B: ChunkPos = ChunkPos { x: 1, y: 0, z: 0 };
const P1: PlayerId = PlayerId(1);
const P2: PlayerId = PlayerId(2);

pub(super) fn tracked(chunk: ChunkPos, res: u64, seq: u64, x: i32) -> Tracked {
    Tracked {
        chunk,
        res,
        seq,
        kind_slot: 3,
        pose: Pose {
            pos_mm: [x, 0, 0],
            vel_mm_s: [0; 3],
            yaw_mdeg: 0,
        },
    }
}
pub(super) fn ents(chunk: ChunkPos, n: u64) -> Vec<(u64, Tracked)> {
    (1..=n)
        .map(|id| (id, tracked(chunk, id, id, id as i32)))
        .collect()
}
pub(super) fn ev(chunk: ChunkPos, seq: u64, res: u64, delta: D) -> Event {
    Event {
        chunk,
        seq,
        res,
        delta,
    }
}
pub(super) fn ver(rev: u64) -> Version {
    Version {
        stream_epoch: 7,
        rev,
    }
}

#[test]
fn subscription_epochs_grow_on_grant_and_revoke_and_gate_requests() {
    let mut s = Subscriptions::new();
    assert_eq!(s.authorize(P1, A, 0), Access::NoAccess, "没授予");
    assert_eq!(s.grant(P1, A), 1);
    assert_eq!(s.grant(P1, A), 1, "重复授予不加代次");
    assert_eq!(s.authorize(P1, A, 0), Access::Granted(1), "首次请求");
    assert_eq!(s.authorize(P1, A, 1), Access::Granted(1));
    assert_eq!(
        s.authorize(P1, A, 5),
        Access::Stale,
        "已授予但客户端代次过期"
    );
    assert_eq!(s.authorize(P1, B, 0), Access::NoAccess, "别的区块");
    assert_eq!(s.authorize(P2, A, 0), Access::NoAccess, "别的玩家");
    assert!(s.revoke(P1, A));
    assert!(!s.revoke(P1, A));
    assert_eq!(s.authorize(P1, A, 1), Access::NoAccess, "撤销后旧代次失效");
    assert_eq!(s.authorize(P1, A, 0), Access::NoAccess);
    assert_eq!(s.grant(P1, A), 3, "重新授予拿到更大的新代次");
    assert_eq!(s.authorize(P1, A, 1), Access::Stale, "旧代次已过期");
}

#[test]
fn revoke_player_and_forget_clean_up() {
    let mut s = Subscriptions::new();
    s.grant(P1, A);
    s.grant(P1, B);
    s.grant(P2, A);
    let mut gone = s.revoke_player(P1);
    gone.sort();
    assert_eq!(gone, vec![A, B]);
    assert_eq!(s.authorize(P2, A, 0), Access::Granted(1), "不影响别人");
    s.forget_player(P1);
    assert_eq!(s.len(), 1);
}

#[test]
fn store_page_rejects_a_stale_subscription_epoch_and_drops_the_snapshot() {
    let mut store = SnapshotStore::new(StoreConfig::default());
    let id = store.begin(P1, A, 2, ver(1), ents(A, 4), 0).unwrap();
    assert_eq!(store.page(id, P1, A, 1, 0, 2, 0), PageResult::NoAccess);
    assert_eq!(store.stats().staged, 0);
    let id = store.begin(P1, A, 2, ver(1), ents(A, 4), 0).unwrap();
    assert_eq!(
        store.page(id, P2, A, 2, 0, 2, 0),
        PageResult::Restart,
        "别的玩家不能读"
    );
}

#[test]
fn staging_budgets_refuse_new_snapshots_without_evicting_others() {
    let one = 64 + 10 * std::mem::size_of::<(u64, Tracked)>();
    let cfg = StoreConfig {
        per_player_bytes: one * 2,
        total_bytes: one * 3,
        ttl_ms: 1000,
        done_grace_ms: 1000,
    };
    let mut store = SnapshotStore::new(cfg);
    let a1 = store.begin(P1, A, 1, ver(1), ents(A, 10), 0).unwrap();
    store.begin(P1, B, 1, ver(1), ents(B, 10), 0).unwrap();
    // 玩家 1 已到个人上限：第三份被拒绝，已有的不受影响。
    let c = ChunkPos { x: 2, y: 0, z: 0 };
    assert_eq!(
        store.begin(P1, c, 1, ver(1), ents(c, 10), 0),
        Err(Refuse::Budget)
    );
    assert!(matches!(
        store.page(a1, P1, A, 1, 0, 5, 0),
        PageResult::Page { .. }
    ));
    // 玩家 2 能用到全服上限，再多一份就被拒绝。
    store.begin(P2, A, 1, ver(1), ents(A, 10), 0).unwrap();
    assert_eq!(
        store.begin(P2, B, 1, ver(1), ents(B, 10), 0),
        Err(Refuse::Budget)
    );
    assert!(store.stats().bytes <= one * 3);
    assert_eq!(store.stats().refused, 2);
    assert_eq!(store.player_bytes(P1), one * 2);
    // 同一区块重新开始：先替换旧的再核对，不会因为旧的占着预算而被拒绝。
    store.begin(P1, A, 1, ver(2), ents(A, 10), 0).unwrap();
    store.drop_player(P1);
    assert_eq!(store.player_bytes(P1), 0);
    assert_eq!(store.stats().bytes, one);
}
