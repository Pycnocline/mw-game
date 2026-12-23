//! 地形加载等待队列与超时合并、授权保留回归测试。

use super::*;
use crate::authority::{hash_ticket, AuthorityGrants};
use std::fs;

fn wait(player_id: u64, ticket: [u8; 32]) -> (Waiting, oneshot::Receiver<Result<()>>) {
    let (tx, rx) = oneshot::channel();
    (
        Waiting {
            id: 0,
            player: PlayerId(player_id),
            ticket,
            result: tx,
        },
        rx,
    )
}

fn grants_for(player_id: u64, ticket: [u8; 32]) -> AuthorityGrants {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("access");
    let mut text = String::from("revision 1\n");
    use std::fmt::Write;
    for b in hash_ticket(&ticket) {
        write!(text, "{b:02x}").unwrap();
    }
    writeln!(text, " {player_id} 1 0 0 0").unwrap();
    writeln!(text, "region {player_id} edit -32 -8 -32 32 8 32").unwrap();
    fs::write(&file, text).unwrap();
    let (_, grants) = AuthorityGrants::from_access_file(&file).unwrap();
    grants
}

#[test]
fn one_load_per_key_bounds_waiters_and_releases_slots() {
    let mut pending = Pending::default();
    let p = ChunkPos::new(1, 2, 3);
    let mut rxs = Vec::new();
    let (w, rx) = wait(1, [1; 32]);
    rxs.push(rx);
    assert!(pending.add(p, w).unwrap().0);
    for _ in 1..PLAYER_LIMIT {
        let (w, rx) = wait(1, [1; 32]);
        rxs.push(rx);
        assert!(!pending.add(p, w).unwrap().0);
    }
    let (w, _rx) = wait(1, [1; 32]);
    assert!(pending.add(p, w).is_err());
    let (w, rx) = wait(2, [2; 32]);
    rxs.push(rx);
    assert!(!pending.add(p, w).unwrap().0);
    assert_eq!(pending.take(p).len(), PLAYER_LIMIT + 1);
    assert!(pending.counts.is_empty());
    assert_eq!(pending.total, 0);
    let (w, _rx) = wait(1, [1; 32]);
    assert!(pending.add(p, w).unwrap().0);
}

#[test]
fn canceled_waiter_releases_slot_and_coalesces_retry() {
    let mut pending = Pending::default();
    let p = ChunkPos::new(2, 0, -1);
    let (w1, _rx1) = wait(1, [1; 32]);
    let (first, id1) = pending.add(p, w1).unwrap();
    assert!(first);
    pending.cancel_waiter(p, id1);
    assert_eq!(pending.total, 0);
    assert!(pending.counts.is_empty());
    assert!(pending.keys.contains_key(&p), "在途键必须保留以合并重试");
    let (w2, _rx2) = wait(1, [1; 32]);
    let (first2, id2) = pending.add(p, w2).unwrap();
    assert!(!first2, "后续重试应并入已有在途任务，不得重复生成");
    assert_ne!(id1, id2);
    assert_eq!(pending.total, 1);
    assert_eq!(pending.counts.get(&PlayerId(1)), Some(&1));
}

#[test]
fn work_stays_needed_after_timeout_while_owner_is_authorized() {
    let ticket = [7u8; 32];
    let grants = grants_for(1, ticket);
    grants.track_position(PlayerId(1), [8.0, 0.0, 8.0]);
    let p = ChunkPos::new(1, 0, 1);
    let pending = Arc::new(Mutex::new(Pending::default()));
    let (w, rx) = wait(1, ticket);
    let (first, id) = pending.lock().unwrap().add(p, w).unwrap();
    assert!(first);
    let work = Work {
        pending: pending.clone(),
        pos: p,
        dim: mw_worldgen::dimension::DimensionId::main(),
        owner: ticket,
    };
    drop(rx);
    pending.lock().unwrap().cancel_waiter(p, id);
    assert!(work.needed(&grants), "超时后只要发起方仍具授权仍须完成挂载");
    grants.clear_position(PlayerId(1));
    assert!(!work.needed(&grants), "发起方离场后应放弃加载");
}
