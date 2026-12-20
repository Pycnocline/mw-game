//! 聊天分页只确认本页。跨实例重连不能向新世界重发旧命令。

use super::*;
use crate::{Mode, PlayerId, Trust};
use mw_network::authority::{ChatBatch, ChatMessage};
use mw_world::Registry;

fn worker() -> (Worker, mpsc::Receiver<SessionEvent>) {
    let cfg = RemoteConfig {
        expected_packs: crate::PackRequirements::empty(crate::ENGINE_VERSION),
        appearance_pack: None,
        addr: "127.0.0.1:1".parse().unwrap(),
        trust: Trust::Inspect,
        ticket: [37; 32],
        mode: Mode::Tcp,
    };
    let (tx, rx) = mpsc::channel();
    let (source, _) = RemoteChunkSource::pair();
    (Worker::new(cfg, Arc::new(Registry::new()), source, tx), rx)
}

#[tokio::test]
async fn pagination_does_not_skip_the_next_page_or_duplicate_an_overlap() {
    let (mut w, rx) = worker();
    let page = |range: std::ops::RangeInclusive<u64>| ChatBatch {
        latest_seq: 80,
        truncated: false,
        messages: range
            .map(|seq| ChatMessage {
                seq,
                msg_id: seq,
                sender: PlayerId(1),
                kind: ChatKind::Say,
                text: seq.to_string(),
            })
            .collect(),
    };
    w.apply_chat_batch(page(1..=64));
    assert_eq!(w.chat_cursor, 64);
    w.apply_chat_batch(page(64..=80));
    let seqs = rx
        .try_iter()
        .map(|e| match e {
            SessionEvent::ChatMessage { seq, .. } => seq,
            _ => panic!("unexpected chat event"),
        })
        .collect::<Vec<_>>();
    assert_eq!(seqs, (1..=80).collect::<Vec<_>>());
}

#[tokio::test]
async fn server_restart_discards_pending_and_still_queued_requests() {
    let (mut w, rx) = worker();
    let (id, _) = w.srv_outbox.submit(b"/time add 1".to_vec()).unwrap();
    w.srv_outbox.pause();
    w.chat_cursor = 121;
    w.queued_srv_cmds.push_back("/weather clear".to_owned());
    w.enqueue_chat(ChatKind::Say, "old".to_owned());
    w.expire_server_requests();
    w.min_server_serial = 2;
    w.handle_msg(WorkerMsg::SendServerCmd {
        serial: 1,
        line: "/time add 2".into(),
    });
    assert!(w.queued_srv_cmds.is_empty());
    assert!(w.srv_outbox.resume().is_empty());
    assert!(w.pending_chat.is_empty());
    assert_eq!(w.chat_cursor, 0);
    assert!(rx.try_iter().any(|e| matches!(e,
        SessionEvent::ServerCommandResult { ok: false, op, .. } if op == id
    )));
    w.handle_msg(WorkerMsg::SendServerCmd {
        serial: 2,
        line: "/time query".into(),
    });
    assert_eq!(w.queued_srv_cmds.len(), 1);
}
