//! 双协议真实回环。绑定授权玩家，重连只回放原回执，区块和实体按同一修订号安装。
use anyhow::Result;
use mw_network::{
    identity::Identity,
    snapshot::Transfer,
    sync::{Client, Entity, Publication, Scene, SyncService},
    trust::Trust,
    Mode, Server, Transport,
};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, NameTable, Registry};
use std::{
    collections::BTreeMap,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
};

const POS: ChunkPos = ChunkPos::new(-7, 1, 3);
fn blocks() -> Registry {
    let mut r = Registry::new();
    for key in ["base:sand", "base:stone"] {
        r.register(BlockDef::solid(key, 1)).unwrap();
    }
    r
}
fn initial() -> Scene {
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::from_index(9), BlockId(1));
    let entity = Entity {
        kind: 2,
        pos: [1, 2, 3],
        data: vec![10; 64],
    };
    Scene {
        pos: POS,
        revision: 12,
        chunk,
        entities: BTreeMap::from([(7, entity.clone()), (10, entity)]),
        tones: None,
    }
}
fn publication(s: Scene) -> Result<Publication> {
    Publication::new(
        s,
        Arc::new(NameTable::from_names(vec![
            "base:air".into(),
            "base:stone".into(),
            "base:sand".into(),
        ])),
    )
}

#[tokio::test]
async fn authenticated_replay_and_scene_delta_across_transports() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(home.path())?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id).await?;
    let addr = server.local_addr();
    let current = Arc::new(Mutex::new(publication(initial())?));
    let source = current.clone();
    let hits = Arc::new(AtomicUsize::new(0));
    let count = hits.clone();
    let service = SyncService::new(
        |ticket, pos| match (ticket, pos) {
            (x, POS) if *x == [1; 32] => Some((PlayerId(3), 11)),
            (x, POS) if *x == [2; 32] => Some((PlayerId(3), 12)),
            (x, POS) if *x == [3; 32] => Some((PlayerId(6), 11)),
            _ => None,
        },
        move |player, pos| {
            assert_eq!(pos, POS);
            count.fetch_add(1, Ordering::SeqCst);
            if player == PlayerId(3) {
                return Some(source.lock().unwrap().clone());
            }
            let mut hidden = initial();
            hidden.entities.clear();
            publication(hidden).ok()
        },
    );
    tokio::spawn(server.with_sync(service).run());
    let client = |n| Client::new(addr, Trust::Pinned(id.fingerprint()), [n; 32]);
    let a = client(1);
    let blocks = blocks();
    assert!(client(0)
        .fetch(Mode::Quic, OpId(1), POS, None, &blocks)
        .await
        .is_err());
    assert!(a
        .fetch(Mode::Tcp, OpId(1), ChunkPos::new(0, 0, 0), None, &blocks)
        .await
        .is_err());
    assert_eq!(hits.load(Ordering::SeqCst), 0);
    let (path, how, first) = a.fetch(Mode::Quic, OpId(1), POS, None, &blocks).await?;
    assert_eq!((path, how), (Transport::Quic, Transfer::Full));
    assert_eq!(first.scene().chunk.get(LocalPos::from_index(9)), BlockId(2));
    assert_eq!(first.scene().entities.len(), 2);
    let mut next = initial();
    next.revision += 1;
    next.chunk.set(LocalPos::from_index(10), BlockId(2));
    next.entities.remove(&10);
    let e = next.entities.get_mut(&7).unwrap();
    e.pos[0] = 4;
    e.data[5] = 77;
    next.entities.insert(
        13,
        Entity {
            kind: 8,
            pos: [1, 0, 0],
            data: vec![],
        },
    );
    current.lock().unwrap().advance(next.clone())?;
    let (path, _, replayed) = a.fetch(Mode::Tcp, OpId(1), POS, None, &blocks).await?;
    assert_eq!(path, Transport::Tcp);
    assert_eq!(replayed, first);
    assert!(a
        .fetch(Mode::Tcp, OpId(1), POS, Some(&first), &blocks)
        .await
        .is_err());
    assert!(client(2)
        .fetch(Mode::Tcp, OpId(2), POS, None, &blocks)
        .await
        .is_err());
    assert_eq!(hits.load(Ordering::SeqCst), 1);
    let (_, how, updated) = a
        .fetch(Mode::Tcp, OpId(2), POS, Some(&first), &blocks)
        .await?;
    assert_eq!(how, Transfer::Delta);
    assert_eq!(updated.scene().revision, 13);
    assert_eq!(
        updated.scene().chunk.get(LocalPos::from_index(10)),
        BlockId(1)
    );
    assert_eq!(updated.scene().entities, next.entities);
    let (_, _, other) = client(3)
        .fetch(Mode::Tcp, OpId(1), POS, None, &blocks)
        .await?;
    assert!(other.scene().entities.is_empty());
    let (_, how, unchanged) = a
        .fetch(Mode::Quic, OpId(3), POS, Some(&updated), &blocks)
        .await?;
    assert_eq!(how, Transfer::Unchanged);
    assert_eq!(unchanged, updated);
    next.revision = 15;
    current.lock().unwrap().advance(next)?;
    let (_, how, fresh) = a
        .fetch(Mode::Tcp, OpId(4), POS, Some(&first), &blocks)
        .await?;
    assert_eq!(how, Transfer::Full);
    assert_eq!(fresh.scene().revision, 15);
    Ok(())
}

#[tokio::test]
async fn item_table_remaps_across_order_and_appends_incrementally() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(home.path())?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id).await?;
    let addr = server.local_addr();
    let srv_blocks = Arc::new(NameTable::from_names(vec![
        "base:air".into(),
        "base:stone".into(),
    ]));
    let srv_items = Arc::new(NameTable::from_names(vec![
        "base:copper".into(),
        "base:iron".into(),
    ]));
    let cli_items = vec![
        "base:wood".to_owned(),
        "base:iron".to_owned(),
        "base:copper".to_owned(),
    ];
    let drop_entity = |slot: u32, count: u32| Entity {
        kind: mw_wire::DROP_ENTITY_KIND,
        pos: [100, 200, 300],
        data: mw_wire::encode_drop_payload(mw_wire::DropPayload {
            item_slot: slot,
            count,
        })
        .to_vec(),
    };
    let mut scene = Scene {
        pos: POS,
        revision: 1,
        chunk: Chunk::default(),
        entities: BTreeMap::from([(1, drop_entity(1, 5))]),
        tones: None,
    };
    let current = Arc::new(Mutex::new(Publication::new_with_items(
        scene.clone(),
        srv_blocks.clone(),
        srv_items,
    )?));
    let source = current.clone();
    let service = SyncService::new(
        |_, _| Some((PlayerId(9), 1)),
        move |_, _| Some(source.lock().unwrap().clone()),
    );
    tokio::spawn(server.with_sync(service).run());

    let client = Client::new(addr, Trust::Pinned(id.fingerprint()), [9; 32]);
    let reg = blocks();
    let (_, how, v1) = client
        .fetch_with_items(Mode::Quic, OpId(1), POS, None, &reg, &cli_items)
        .await?;
    assert_eq!(how, Transfer::Full);
    let d1 = v1.scene().entities.get(&1).unwrap();
    assert_eq!(v1.drop_item_name(d1), Some("base:iron"));
    assert_eq!(&d1.data[..4], &1u32.to_le_bytes());

    // 仅追加物品表并新增掉落物，区块名表不重发；客户端按新顺序映射铜锭至槽位 2。
    let srv_blocks2 = Arc::new(NameTable::from_names(vec![
        "base:air".into(),
        "base:stone".into(),
        "base:sand".into(),
    ]));
    let srv_items2 = Arc::new(NameTable::from_names(vec![
        "base:copper".into(),
        "base:iron".into(),
        "base:wood".into(),
    ]));
    scene.revision = 2;
    scene.chunk.set(LocalPos::from_index(1), BlockId(2));
    scene.entities.insert(2, drop_entity(2, 3));
    current
        .lock()
        .unwrap()
        .advance_with_tables(scene.clone(), srv_blocks2.clone(), srv_items2)?;
    let (_, how, v2) = client
        .fetch_with_items(Mode::Tcp, OpId(2), POS, Some(&v1), &reg, &cli_items)
        .await?;
    assert_eq!(how, Transfer::Delta);
    assert_eq!(
        v2.block_table().names(),
        ["base:air", "base:stone", "base:sand"]
    );
    assert_eq!(
        v2.item_table().names(),
        ["base:copper", "base:iron", "base:wood"]
    );
    let d2 = v2.scene().entities.get(&2).unwrap();
    assert_eq!(v2.drop_item_name(d2), Some("base:wood"));
    assert_eq!(&d2.data[..4], &0u32.to_le_bytes());

    // 未知物品必须拒绝，绝不回退为 0 号物品。
    let srv_items3 = Arc::new(NameTable::from_names(vec![
        "base:copper".into(),
        "base:iron".into(),
        "base:wood".into(),
        "base:unregistered".into(),
    ]));
    scene.revision = 3;
    scene.entities.insert(3, drop_entity(3, 1));
    current
        .lock()
        .unwrap()
        .advance_with_tables(scene, srv_blocks2, srv_items3)?;
    assert!(client
        .fetch_with_items(Mode::Tcp, OpId(3), POS, Some(&v2), &reg, &cli_items)
        .await
        .is_err());
    Ok(())
}

#[tokio::test]
async fn retry_after_missing_scene_and_silent_udp() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(home.path())?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Tcp, &id).await?;
    let addr = server.local_addr();
    let _drop_udp = tokio::net::UdpSocket::bind(addr).await?;
    let reads = AtomicUsize::new(0);
    let value = publication(initial())?;
    let service = SyncService::new(
        |_, _| Some((PlayerId(5), 1)),
        move |_, _| (reads.fetch_add(1, Ordering::SeqCst) > 0).then(|| value.clone()),
    );
    tokio::spawn(server.with_sync(service).run());
    let client = Client::new(addr, Trust::Pinned(id.fingerprint()), [1; 32]);
    let reg = blocks();
    assert!(client
        .fetch(Mode::Tcp, OpId(1), POS, None, &reg)
        .await
        .is_err());
    let (path, how, _) = client.fetch(Mode::Auto, OpId(1), POS, None, &reg).await?;
    assert_eq!((path, how), (Transport::Tcp, Transfer::Full));
    // 去重窗口为 16：第 17 个操作号完成后，最早的 OpId(1) 被淘汰，重发被判过期。
    for i in 2..=17 {
        client.fetch(Mode::Tcp, OpId(i), POS, None, &reg).await?;
    }
    assert!(client
        .fetch(Mode::Tcp, OpId(1), POS, None, &reg)
        .await
        .is_err());
    Ok(())
}
