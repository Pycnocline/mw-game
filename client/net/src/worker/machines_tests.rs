//! 机器查询的排队规则：同坐标合并、队满报失败，且不触网。

use super::*;
use crate::{Mode, Trust};
use mw_world::Registry;

fn worker() -> (Worker, mpsc::Receiver<SessionEvent>) {
    let cfg = RemoteConfig {
        expected_packs: crate::PackRequirements::empty(crate::ENGINE_VERSION),
        appearance_pack: None,
        addr: "127.0.0.1:1".parse().unwrap(),
        trust: Trust::Inspect,
        ticket: [38; 32],
        mode: Mode::Tcp,
    };
    let (tx, rx) = mpsc::channel();
    let (source, _) = RemoteChunkSource::pair();
    (Worker::new(cfg, Arc::new(Registry::new()), source, tx), rx)
}

#[tokio::test]
async fn queries_for_the_same_machine_merge_and_a_full_queue_fails_fast() {
    let (mut w, rx) = worker();
    w.handle_msg(WorkerMsg::QueryMachine([1, 2, 3]));
    w.handle_msg(WorkerMsg::QueryMachine([1, 2, 3]));
    assert_eq!(w.queued_machines.len(), 1);
    for i in 0..machines::MAX_QUEUED_MACHINES as i32 {
        w.handle_msg(WorkerMsg::QueryMachine([i, 0, 0]));
    }
    assert_eq!(w.queued_machines.len(), machines::MAX_QUEUED_MACHINES);
    let failed: Vec<_> = rx
        .try_iter()
        .filter_map(|e| match e {
            SessionEvent::MachineQueryFailed { pos, .. } => Some(pos),
            _ => None,
        })
        .collect();
    assert_eq!(failed.len(), 1, "只有越过上限的那一条被拒");
    // 未连接时不发请求：冲刷是空操作，队列原样保留。
    w.flush_machine_queries().await;
    assert_eq!(w.queued_machines.len(), machines::MAX_QUEUED_MACHINES);
}
