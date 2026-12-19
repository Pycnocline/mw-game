//! 双协议加密回环验证生物 `"actor"` 名称表对齐、增量同步与未知种类拒绝。

use anyhow::Result;
use mw_network::{
    identity::Identity,
    sync::{sync_actors, ActorClient, ActorPublication, ActorSyncService},
    trust::Trust,
    Mode, Server,
};
use mw_runtime::{ActorBook, ActorDelta, ActorPose, ActorSpec, NameTable, Residency};
use std::{collections::BTreeMap, sync::Arc};

fn spec() -> ActorSpec {
    ActorSpec {
        half_width_mm: 350,
        height_mm: 1_200,
        speed_mm_s: 1_000,
        residency: Residency::Persistent,
    }
}

const TICKET: [u8; 32] = [7; 32];

/// 内部测试用的全世界生物同步服务：只认 `TICKET`。
fn service(publication: ActorPublication) -> ActorSyncService {
    ActorSyncService::world_wide(publication, |ticket| {
        (*ticket == TICKET).then_some((mw_session::PlayerId(7), 1))
    })
}

#[test]
fn publication_rejects_unknown_kind_and_remaps_client_handles() -> Result<()> {
    let server_names =
        NameTable::from_names(vec!["base:alpha".into(), "base:wanderer".into()]).unwrap();
    let client_names =
        NameTable::from_names(vec!["base:wanderer".into(), "base:zebra".into()]).unwrap();
    let mut pub_ = ActorPublication::new(&server_names)?;
    let mut client = ActorClient::new(&client_names);
    let table_frame = pub_.table_frame_from(0)?.expect("initial table frame");
    client.apply_table_frame(&table_frame)?;

    let mut book = ActorBook::new();
    let pose = ActorPose {
        pos_mm: [1_000, 64_000, -2_000],
        vel_mm_s: [0; 3],
        yaw_mdeg: 90_000,
    };
    let id = book.spawn(
        server_names.handle("base:wanderer").unwrap(),
        spec(),
        pose,
        0,
    );
    let delta_frame = pub_
        .publish_deltas(&[ActorDelta::Spawned(*book.get(id).unwrap())])?
        .expect("spawn frame");
    client.apply_delta_frame(&delta_frame)?;
    assert_eq!(
        client.local_handle(id),
        client_names.handle("base:wanderer")
    );
    assert_ne!(
        client.local_handle(id),
        server_names.handle("base:wanderer")
    );

    // Server appends an unknown kind and spawns it: client rejects without falling back to slot 0.
    let ext = pub_.extend_table(&["base:unknown".into()])?;
    client.apply_table_frame(&ext)?;
    let unknown_rec = mw_runtime::ActorRecord {
        id: 99,
        kind: mw_runtime::Handle(2),
        pose,
        residency: Residency::Ephemeral,
        next_turn_ms: 0,
    };
    let bad_frame = pub_
        .publish_deltas(&[ActorDelta::Spawned(unknown_rec)])?
        .expect("unknown spawn frame");
    assert!(client.apply_delta_frame(&bad_frame).is_err());
    assert_eq!(client.len(), 1);
    assert_eq!(client.revision(), 1);
    Ok(())
}

#[tokio::test]
async fn actor_sync_loopback_over_quic_and_tcp_sends_deltas_only() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(home.path())?;
    let trust = Trust::Pinned(id.fingerprint());
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id).await?;
    let addr = server.local_addr();

    let server_names =
        NameTable::from_names(vec!["base:alpha".into(), "base:wanderer".into()]).unwrap();
    let client_names =
        NameTable::from_names(vec!["base:wanderer".into(), "base:zebra".into()]).unwrap();
    let wanderer_srv = server_names.handle("base:wanderer").unwrap();
    let wanderer_cli = client_names.handle("base:wanderer").unwrap();

    let mut book = ActorBook::new();
    let actor_id = book.spawn(
        wanderer_srv,
        spec(),
        ActorPose {
            pos_mm: [2_000, 64_000, 3_000],
            vel_mm_s: [0; 3],
            yaw_mdeg: 0,
        },
        0,
    );
    let mut pub_ = ActorPublication::new(&server_names)?;
    pub_.publish_deltas(&[ActorDelta::Spawned(*book.get(actor_id).unwrap())])?;
    let service = Arc::new(service(pub_));
    tokio::spawn(server.with_actors(service.clone()).run());

    let mut client = ActorClient::new(&client_names);
    let (_, count) = sync_actors(addr, Mode::Quic, trust.clone(), TICKET, &mut client).await?;
    assert_eq!(count, 2, "initial sync sends table + spawn batch");
    assert_eq!(client.local_handle(actor_id), Some(wanderer_cli));
    assert_eq!(client.get(actor_id).unwrap().pos_mm, [2_000, 64_000, 3_000]);

    // Step deterministically and publish only incremental Moved deltas.
    let specs = BTreeMap::from([(wanderer_srv, spec())]);
    let moved = book.step_passive(0, 1_500, 42, &specs);
    assert!(!moved.is_empty());
    service.update(|p| {
        p.publish_deltas(&moved)?;
        Ok(())
    })?;
    let (_, count) = sync_actors(addr, Mode::Tcp, trust.clone(), TICKET, &mut client).await?;
    assert_eq!(count, 1, "incremental sync sends only delta batch");
    assert_eq!(
        client.get(actor_id).unwrap().pos_mm,
        book.get(actor_id).unwrap().pose.pos_mm
    );
    assert_eq!(client.revision(), 2);

    // Repeating with no changes transmits zero frames.
    let (_, count) = sync_actors(addr, Mode::Quic, trust.clone(), TICKET, &mut client).await?;
    assert_eq!(count, 0);

    // Despawn transmits a single Removed delta.
    let removed = book.remove(actor_id).unwrap();
    service.update(|p| {
        p.publish_deltas(&[ActorDelta::Removed { id: removed.id }])?;
        Ok(())
    })?;
    let (_, count) = sync_actors(addr, Mode::Tcp, trust, TICKET, &mut client).await?;
    assert_eq!(count, 1);
    assert!(client.is_empty());
    assert_eq!(client.revision(), 3);
    Ok(())
}

#[test]
fn publication_keeps_only_recent_batches_but_catch_up_is_unchanged() -> Result<()> {
    let names = NameTable::from_names(vec!["base:wanderer".into()]).unwrap();
    let mut pub_ = ActorPublication::new(&names)?;
    let mut book = ActorBook::new();
    let pose = ActorPose {
        pos_mm: [0; 3],
        vel_mm_s: [0; 3],
        yaw_mdeg: 0,
    };
    let id = book.spawn(names.handle("base:wanderer").unwrap(), spec(), pose, 0);
    for i in 0..1_000 {
        let moved = ActorPose {
            pos_mm: [i, 0, 0],
            ..pose
        };
        pub_.publish_deltas(&[ActorDelta::Moved { id, pose: moved }])?;
    }
    assert_eq!(pub_.revision(), 1_000);
    assert!(pub_.retained_batches() <= 256, "帧缓存必须有上界");
    let table = usize::from(pub_.table_frame_from(0)?.is_some());
    // 落后不超过上限的客户端照常追赶；超过上限仍被拒绝，与淘汰前一致。
    assert_eq!(pub_.updates_since(1, 1_000)?.len(), 0);
    assert_eq!(pub_.updates_since(1, 1_000 - 5)?.len(), 5);
    assert_eq!(pub_.updates_since(1, 1_000 - 256)?.len(), 256);
    assert!(pub_.updates_since(1, 1_000 - 257).is_err());
    assert!(pub_.updates_since(1, 0).is_err());
    assert_eq!(pub_.updates_since(0, 1_000)?.len(), table);
    Ok(())
}

/// 6 个批次，每批接近 1 MiB（单帧上限），总量超过 4 MiB 的单次回复预算。
const BATCHES: u64 = 6;
const PER_BATCH: u64 = 85_000;

fn big_publication() -> Result<(ActorPublication, NameTable, Vec<usize>)> {
    let names = NameTable::from_names(vec!["base:wanderer".into()]).unwrap();
    let mut pub_ = ActorPublication::new(&names)?;
    let pose = ActorPose {
        pos_mm: [0; 3],
        vel_mm_s: [0; 3],
        yaw_mdeg: 0,
    };
    let mut sizes = Vec::new();
    for batch in 0..BATCHES {
        let deltas: Vec<_> = (0..PER_BATCH)
            .map(|i| {
                ActorDelta::Spawned(mw_runtime::ActorRecord {
                    id: batch * PER_BATCH + i + 1,
                    kind: mw_runtime::Handle(0),
                    pose,
                    residency: Residency::Ephemeral,
                    next_turn_ms: 0,
                })
            })
            .collect();
        let frame = pub_.publish_deltas(&deltas)?.expect("frame");
        assert!(
            frame.len() > 800_000 && frame.len() <= 1 << 20,
            "{}",
            frame.len()
        );
        sizes.push(frame.len());
    }
    Ok((pub_, names, sizes))
}

#[test]
fn reply_budget_cuts_at_whole_batches_with_exact_boundaries() -> Result<()> {
    let (pub_, _, sizes) = big_publication()?;
    let need = |n: usize| 4 + sizes[..n].iter().map(|s| 4 + s).sum::<usize>();
    // 已有名称表（长度 1），所以回复里只有增量帧。
    assert_eq!(
        pub_.updates_within(1, 0, need(2))?.len(),
        2,
        "恰好放得下两批"
    );
    assert_eq!(
        pub_.updates_within(1, 0, need(2) - 1)?.len(),
        1,
        "少一个字节就只剩一批"
    );
    assert_eq!(
        pub_.updates_within(1, 0, need(BATCHES as usize))?.len(),
        BATCHES as usize
    );
    assert_eq!(
        pub_.updates_within(1, 0, 4)?.len(),
        0,
        "预算只够计数时不返回任何批"
    );
    let capped = pub_.updates_within(1, 0, mw_network::sync::MAX_REPLY_BYTES)?;
    let total = 4 + capped.iter().map(|f| 4 + f.len()).sum::<usize>();
    assert!(!capped.is_empty() && capped.len() < BATCHES as usize);
    assert!(total <= mw_network::sync::MAX_REPLY_BYTES);
    // 需要名称表时，名称表帧占预算且必须放得下。
    assert!(pub_.updates_within(0, 0, 8).is_err());
    // 从中间修订号继续：只给后面的批次。
    assert_eq!(pub_.updates_within(1, 4, need(BATCHES as usize))?.len(), 2);
    Ok(())
}

#[tokio::test]
async fn oversized_catch_up_is_segmented_over_quic_and_tcp() -> Result<()> {
    let (pub_, names, _) = big_publication()?;
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(home.path())?;
    let trust = Trust::Pinned(id.fingerprint());
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id).await?;
    let addr = server.local_addr();
    tokio::spawn(server.with_actors(Arc::new(service(pub_))).run());
    for mode in [Mode::Quic, Mode::Tcp] {
        let session = mw_network::Session::new(addr, trust.clone());
        let mut client = ActorClient::new(&names);
        let (mut rounds, mut frames) = (0u64, 0usize);
        while client.revision() < BATCHES {
            let (_, count) =
                mw_network::sync::sync_actors_with(&session, mode, TICKET, &mut client).await?;
            assert!(
                count > 0 && count <= BATCHES as usize,
                "{mode:?}: 单次回复必须被截断"
            );
            frames += count;
            rounds += 1;
            assert!(rounds <= BATCHES, "必须收敛");
        }
        assert!(rounds >= 2, "{mode:?}: 至少分两段");
        assert_eq!(
            frames,
            BATCHES as usize + 1,
            "名称表 1 帧 + 全部增量批次，不重复不遗漏"
        );
        assert_eq!(client.len() as u64, BATCHES * PER_BATCH);
    }
    Ok(())
}
