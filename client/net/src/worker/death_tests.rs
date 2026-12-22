//! 死亡通知的去重规则：只认严格更大的序号，且不触网。

use super::*;
use crate::{Mode, Trust};
use mw_network::authority::DeathNotice;
use mw_world::Registry;

fn worker() -> (Worker, mpsc::Receiver<SessionEvent>) {
    let cfg = RemoteConfig {
        expected_packs: crate::PackRequirements::empty(crate::ENGINE_VERSION),
        appearance_pack: None,
        addr: "127.0.0.1:1".parse().unwrap(),
        trust: Trust::Inspect,
        ticket: [39; 32],
        mode: Mode::Tcp,
    };
    let (tx, rx) = mpsc::channel();
    let (source, _) = RemoteChunkSource::pair();
    (Worker::new(cfg, Arc::new(Registry::new()), source, tx), rx)
}

fn died(rx: &mpsc::Receiver<SessionEvent>) -> Vec<(u64, Option<[i32; 3]>, u32)> {
    rx.try_iter()
        .filter_map(|e| match e {
            SessionEvent::Died {
                seq, relic, moved, ..
            } => Some((seq, relic, moved)),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn only_a_strictly_newer_sequence_raises_an_event() {
    let (mut w, rx) = worker();
    // 序号 0 表示服务端没有更新的死亡。
    w.note_death(DeathNotice::NONE);
    assert!(died(&rx).is_empty());
    w.note_death(DeathNotice {
        seq: 1,
        relic: Some([4, -2, 9]),
        moved: 12,
        cause: DeathNotice::NONE.cause,
    });
    assert_eq!(died(&rx), vec![(1, Some([4, -2, 9]), 12)]);
    // 同号重复（例如重连后再次取到）不再发。
    w.note_death(DeathNotice {
        seq: 1,
        relic: Some([4, -2, 9]),
        moved: 12,
        cause: DeathNotice::NONE.cause,
    });
    assert!(died(&rx).is_empty());
    // 比已见过的小的序号也被忽略。
    w.note_death(DeathNotice {
        seq: 0,
        relic: None,
        moved: 0,
        cause: DeathNotice::NONE.cause,
    });
    assert!(died(&rx).is_empty());
    // 跳号：下一次死亡序号为 3，没有遗物箱。
    w.note_death(DeathNotice {
        seq: 3,
        relic: None,
        moved: 0,
        cause: DeathNotice::NONE.cause,
    });
    assert_eq!(died(&rx), vec![(3, None, 0)]);
    assert_eq!(w.death_seen.seq, 3);
}

#[tokio::test]
async fn polling_while_disconnected_keeps_the_cursor() {
    let (mut w, rx) = worker();
    w.death_seen.seq = 5;
    w.note_death(DeathNotice {
        seq: 5,
        relic: None,
        moved: 0,
        cause: DeathNotice::NONE.cause,
    });
    assert!(died(&rx).is_empty());
    assert_eq!(w.death_seen.seq, 5);
}
