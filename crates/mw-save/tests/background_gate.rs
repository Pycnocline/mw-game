//! 后台写盘：序号保护、失败重试、读写分离与背压。

mod background_common;
use background_common::*;
use mw_save::background::{Kick, SaveLimits, Saver};
use mw_save::generation::{DirIo, GenStore};
use std::sync::atomic::Ordering;
use std::sync::Arc;

fn baseline(name: &str) -> (std::path::PathBuf, Saver<GateIo>, Switches) {
    let dir = temp(name);
    let mut s = GenStore::open(DirIo::new(&dir).unwrap()).unwrap();
    let mut tx = s.begin_commit();
    tx.set_meta(b"seed 1\n".to_vec());
    tx.commit(0).unwrap();
    let sw = Switches::default();
    let io = GateIo {
        inner: DirIo::new(&dir).unwrap(),
        sw: sw.clone(),
    };
    (dir, Saver::new(GenStore::open(io).unwrap()), sw)
}

#[test]
fn newer_version_survives_ack_of_older_batch() {
    let (dir, mut sv, sw) = baseline("seq");
    sw.set_hold(true);
    let v1 = chunk(10);
    sv.stage_chunk(pos(1), v1);
    assert_eq!(sv.kick(&to_saved(), 1), Kick::Sent);
    sw.wait_entered();
    // 批次在途时重访改成 v2，再次卸载。
    let v2 = chunk(20);
    sv.stage_chunk(pos(1), Arc::clone(&v2));
    sw.set_hold(false);
    sv.barrier(&to_saved(), 2).unwrap();
    assert!(sv.pending().is_empty());
    let r = sv.reader(Box::new(DirIo::open_readonly(&dir).unwrap()));
    assert_eq!(r.read_chunk(pos(1), &identity()).unwrap().unwrap(), *v2);
}

#[test]
fn in_flight_ack_keeps_newer_pending_item() {
    let (_dir, mut sv, sw) = baseline("seq2");
    sw.set_hold(true);
    sv.stage_chunk(pos(1), chunk(10));
    assert_eq!(sv.kick(&to_saved(), 1), Kick::Sent);
    sw.wait_entered();
    sv.stage_chunk(pos(1), chunk(20));
    sw.set_hold(false);
    while sv.outstanding() > 0 {
        sv.poll();
        std::thread::yield_now();
    }
    // 第一批只清得掉序号相符的项，v2 还在。
    assert_eq!(sv.pending().len(), 1);
    sv.barrier(&to_saved(), 2).unwrap();
    assert!(sv.pending().is_empty());
}

#[test]
fn failed_commit_keeps_everything_and_retries() {
    let (dir, mut sv, sw) = baseline("fail");
    sw.fail.store(true, Ordering::SeqCst);
    sv.stage_chunk(pos(3), chunk(5));
    sv.stage_domain("chests", Arc::from(vec![7u8; 8]));
    for _ in 0..3 {
        assert!(sv.barrier(&to_saved(), 1).is_err());
    }
    assert!(sv.failing());
    assert_eq!(sv.pending().len(), 1);
    sw.fail.store(false, Ordering::SeqCst);
    sv.barrier(&to_saved(), 2).unwrap();
    assert_eq!(sv.failures(), 0);
    assert!(sv.pending().is_empty());
    let store = GenStore::open(DirIo::open_readonly(&dir).unwrap()).unwrap();
    assert_eq!(store.read_domain("chests").unwrap().unwrap(), vec![7u8; 8]);
    assert!(store.read_region([0, 0, 0]).unwrap().is_some());
}

#[test]
fn reads_are_not_blocked_while_writer_is_stuck_in_fsync() {
    let (dir, mut sv, sw) = baseline("read");
    sv.stage_chunk(pos(1), chunk(1));
    sv.barrier(&to_saved(), 1).unwrap();
    let reader = sv.reader(Box::new(DirIo::open_readonly(&dir).unwrap()));
    sw.set_hold(true);
    sv.stage_chunk(pos(2), chunk(2));
    assert_eq!(sv.kick(&to_saved(), 2), Kick::Sent);
    sw.wait_entered();
    // 写盘卡住：旧代与未提交区块都读得到。
    assert_eq!(
        reader.read_chunk(pos(1), &identity()).unwrap().unwrap(),
        *chunk(1)
    );
    assert_eq!(
        reader.read_chunk(pos(2), &identity()).unwrap().unwrap(),
        *chunk(2)
    );
    sw.set_hold(false);
    sv.barrier(&to_saved(), 3).unwrap();
}

#[test]
fn backpressure_soft_kick_then_hard_pause_without_dropping() {
    let (_dir, mut sv, sw) = baseline("bp");
    sv.set_limits(SaveLimits {
        soft_chunks: 2,
        soft_bytes: usize::MAX,
        hard_chunks: 4,
        hard_bytes: usize::MAX,
    });
    sw.set_hold(true);
    sv.stage_chunk(pos(1), chunk(1));
    assert!(!sv.needs_early_kick());
    sv.stage_chunk(pos(2), chunk(2));
    assert!(sv.needs_early_kick());
    assert_eq!(sv.kick(&to_saved(), 1), Kick::Sent);
    sw.wait_entered();
    assert_eq!(sv.kick(&to_saved(), 2), Kick::Sent); // 排队
    assert_eq!(sv.kick(&to_saved(), 3), Kick::Busy); // 满载，内容仍在表里
    assert!(!sv.pause_evictions());
    sv.stage_chunk(pos(3), chunk(3));
    sv.stage_chunk(pos(4), chunk(4));
    assert!(sv.pause_evictions());
    assert_eq!(sv.pending().len(), 4);
    sw.set_hold(false);
    sv.barrier(&to_saved(), 4).unwrap();
    assert!(!sv.pause_evictions());
    assert!(sv.pending().is_empty());
}
