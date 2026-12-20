//! 视野轮询、公平重试与在途结果的清理。

use super::*;

#[test]
fn each_retry_visits_every_chunk_and_rotates_the_first_request() {
    for retry in [ActorStatus::Partial, ActorStatus::Deferred] {
        let chunks: Vec<_> = (0..130).map(|x| ChunkPos::new(x, 1, -2)).collect();
        let mut actors = Actors::new(
            64,
            ActorNameTable::default(),
            chunks.clone(),
            Default::default(),
        );
        for &first in chunks.iter().take(3) {
            let mut visited = BTreeSet::new();
            for size in [64, 64, 2] {
                let batch = actors.batch();
                assert_eq!(batch.len(), size);
                if visited.is_empty() {
                    assert_eq!(batch[0], first);
                }
                assert!(batch.iter().all(|&p| visited.insert(p)));
                let mut report = PartReport {
                    current: batch,
                    ..Default::default()
                };
                if visited.len() == 64 {
                    let pos = report.current.remove(0);
                    if retry == ActorStatus::Partial {
                        report.more.push(pos);
                    } else {
                        report.deferred.push(pos);
                    }
                }
                let client = actors.client.take().unwrap();
                actors.install(client, report);
                // 每帧提交相同视野也不能把游标重置到第一批。
                actors.set_chunks(chunks.clone());
            }
            assert_eq!(visited, actors.interest);
        }
    }
}

#[test]
fn leaving_and_immediately_returning_discards_the_inflight_reply() {
    let a = ChunkPos::new(1, 2, 3);
    let b = ChunkPos::new(1, 3, 3);
    let mut actors = Actors::new(
        64,
        ActorNameTable::default(),
        vec![a, b],
        Default::default(),
    );
    assert_eq!(actors.batch(), [a, b]);
    let client = actors.client.take().unwrap();
    actors.set_chunks(vec![b]);
    actors.set_chunks(vec![b, a]);
    actors.install(
        client,
        PartReport {
            more: vec![a],
            current: vec![b],
            ..Default::default()
        },
    );
    let snapshot = actors.feed.latest().unwrap();
    assert!(!snapshot.chunks.contains_key(&a));
    assert_eq!(snapshot.chunks[&b], ActorStatus::Complete);
}

#[tokio::test]
async fn busy_keeps_installed_state_but_rejection_clears_it() {
    use crate::{Mode, Trust};

    let cfg = RemoteConfig {
        addr: "127.0.0.1:1".parse().unwrap(),
        mode: Mode::Tcp,
        ticket: [0; 32],
        trust: Trust::Inspect,
        expected_packs: crate::PackRequirements::empty(crate::ENGINE_VERSION),
        appearance_pack: None,
    };
    let live = LiveClient::new(cfg.addr, cfg.trust.clone(), cfg.ticket);
    let pos = ChunkPos::new(1, 2, 3);
    let mut actors = Actors::new(64, ActorNameTable::default(), vec![pos], Default::default());
    let client = actors.client.take().unwrap();
    actors.install(
        client,
        PartReport {
            current: vec![pos],
            ..Default::default()
        },
    );
    for (failure, retained) in [
        (Failure::Retry("busy".into()), true),
        (Failure::Reset("rejected".into()), false),
    ] {
        let client = actors.client.take().unwrap();
        actors.request = Some(tokio::spawn(async move { (client, Err(failure)) }));
        while actors.request.is_some() {
            tokio::task::yield_now().await;
            actors.tick(&live, &cfg).await;
        }
        let latest = actors.feed.latest().unwrap();
        assert_eq!(latest.chunks.contains_key(&pos), retained);
        assert!(latest.error.is_some());
        assert!(actors.batch().is_empty());
    }
}
