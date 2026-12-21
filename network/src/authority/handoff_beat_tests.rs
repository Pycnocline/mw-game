//! 心跳：每过一秒游戏时间一条，不带域，重放按“跳过”处理。

use super::handoff::HandoffLog;
use mw_journal::Kind;

#[test]
fn a_heartbeat_is_written_once_per_game_second() {
    let dir = tempfile::tempdir().unwrap();
    let mut log = HandoffLog::open(dir.path()).unwrap();
    for now in [1000, 1500, 1990, 2000, 2400, 3500] {
        log.beat(now).unwrap();
    }
    let recs: Vec<_> = log.journal().scan(0).collect::<Result<_, _>>().unwrap();
    let beats: Vec<u64> = recs.iter().map(|r| r.now_ms).collect();
    assert_eq!(beats, vec![1000, 2000, 3500]);
    assert!(recs
        .iter()
        .all(|r| r.kind == Kind::Tick && r.domains.is_empty() && r.pre.is_empty()));
}

#[test]
fn nothing_is_written_before_the_first_second() {
    let dir = tempfile::tempdir().unwrap();
    let mut log = HandoffLog::open(dir.path()).unwrap();
    log.beat(0).unwrap();
    log.beat(999).unwrap();
    assert_eq!(log.journal().scan(0).count(), 0);
}
