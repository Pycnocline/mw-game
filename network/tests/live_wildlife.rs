//! 两个实际加密客户端核对分区授权、生物跨区、环境、掉落同版和边界重启。
mod support;
use anyhow::Result;
use mw_network::{
    authority::{hash_ticket, AuthorityConfig, AuthorityService, LiveClient, WildlifeClient},
    identity::Identity,
    sync::{sync_actors, sync_partition_with, ActorClient, PartClient},
    trust::Trust,
    Mode, RequestError, Server, Session,
};
use mw_runtime::{
    actors_save::encode_actor_names, ActorBook, ActorPose, ActorSpec, Handle, NameTable, Residency,
    Writer,
};
use mw_save::{ChunkStore, DirStore, StateStore};
use mw_session::{OpId, PlayerId};
use mw_world::{
    environment::{Environment, WeatherRegistry, DEFAULT_DAY_MS, WEATHER_RAIN},
    Chunk, ChunkPos,
};
use support::{create_save, make_grants, POS, TICKET};

#[tokio::test]
async fn two_encrypted_views_share_one_clock_and_cross_chunk_lifecycle() -> Result<()> {
    const NEXT: ChunkPos = ChunkPos::new(1, 0, 0);
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = create_save(&dir)?;
    let names = NameTable::from_names(vec!["base:wanderer".into()]).unwrap();
    let mut book = ActorBook::new();
    let id = book.spawn(
        Handle(0),
        ActorSpec {
            half_width_mm: 350,
            height_mm: 1200,
            speed_mm_s: 1400,
            residency: Residency::Persistent,
        },
        ActorPose {
            pos_mm: [15990, 1200, 3000],
            vel_mm_s: [1000, 0, 0],
            yaw_mdeg: 0,
        },
        0,
    );
    book.set_next_turn_ms(id, u64::MAX);
    let mut writer = Writer::new();
    book.encode(&mut writer);
    let mut env = Environment::new(DEFAULT_DAY_MS).unwrap();
    env.set_weather(WEATHER_RAIN, &WeatherRegistry::new())
        .unwrap();
    {
        let mut store = DirStore::open(&dir, &blocks)?;
        store.put(NEXT, &Chunk::default());
        store.write_state("actors", &writer.finish())?;
        store.write_state("actor_names", &encode_actor_names(&names))?;
        store.write_state("environment", &env.to_bytes())?;
        store.flush()?;
    }
    let peer = [55; 32];
    let mut grants = make_grants()?;
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 3, NEXT)?;
    grants.grant(hash_ticket(&peer), PlayerId(8), 1, POS)?;
    let cfg = AuthorityConfig::new(&dir, grants.clone());
    let auth = AuthorityService::open(cfg.clone())?;
    let identity = Identity::load_or_create(&home.path().join("id"))?;
    let trust = Trust::Pinned(identity.fingerprint());
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &identity)
        .await?
        .with_authority(auth.clone());
    let addr = server.local_addr();
    let handle = tokio::spawn(server.run());
    let a = LiveClient::new(addr, trust.clone(), TICKET);
    let b = LiveClient::new(addr, trust.clone(), peer);
    let mut va = WildlifeClient::default();
    let mut vb = WildlifeClient::default();
    for mode in [Mode::Quic, Mode::Tcp] {
        let err = sync_actors(
            addr,
            mode,
            trust.clone(),
            TICKET,
            &mut ActorClient::new(&names),
        )
        .await
        .unwrap_err();
        assert_eq!(RequestError::of(&err), Some(RequestError::Incompatible));
        let unknown = LiveClient::new(addr, trust.clone(), [99; 32]);
        assert!(unknown.fetch_wildlife(mode, &mut va, &[POS]).await.is_err());
    }
    let both = [POS, NEXT];
    // 主线分区客户端直接读取权威端，不经过环境通道或联机封装。
    let session = Session::new(addr, trust.clone());
    let mut parts = PartClient::new(&names);
    let (_, report) = sync_partition_with(&session, Mode::Quic, TICKET, &mut parts, &both).await?;
    assert_eq!(report.current, both);
    let actor = parts.mirror().get(id).unwrap();
    assert_eq!(actor.chunk, POS);
    assert_eq!(parts.local_kind(actor.kind_slot), Some(0));
    assert_eq!(actor.pose.pos_mm, [15990, 1200, 3000]);
    assert!(a
        .fetch_wildlife(Mode::Quic, &mut va, &both)
        .await?
        .is_empty());
    assert_eq!(b.fetch_wildlife(Mode::Tcp, &mut vb, &both).await?, [NEXT]);
    let first = va.view().unwrap();
    assert_eq!(first.actors, vb.view().unwrap().actors);
    assert_eq!(first.env, vb.view().unwrap().env);
    assert_eq!(first.actors[0].id, id);
    assert_eq!(first.env.weather(), WEATHER_RAIN);
    let (_, _, scene) = a
        .fetch_scene(Mode::Tcp, OpId(1), POS, None, &blocks, None)
        .await?;
    let drop = scene.drops().next().unwrap();
    assert_eq!((drop.item.as_str(), drop.count), ("base:iron", 5));
    auth.tick()?;
    a.fetch_wildlife(Mode::Tcp, &mut va, &[NEXT, POS]).await?;
    b.fetch_wildlife(Mode::Quic, &mut vb, &both).await?;
    let moved = va.view().unwrap();
    assert_eq!(moved.actors.len(), 1);
    // 脚下是空气，走这一步的同时开始下落：g·t²/2 = 25 毫米。
    assert_eq!(moved.actors[0].pos_mm, [16040, 1175, 3000]);
    sync_partition_with(&session, Mode::Quic, TICKET, &mut parts, &[NEXT, POS]).await?;
    assert_eq!(parts.mirror().len(), 1);
    let actor = parts.mirror().get(id).unwrap();
    assert_eq!(actor.chunk, NEXT);
    assert_eq!(actor.pose.pos_mm, moved.actors[0].pos_mm);
    assert!(vb.view().unwrap().actors.is_empty());
    assert_eq!(moved.env, vb.view().unwrap().env);
    assert_eq!(moved.env.sim_ms(), 50);
    for pos in both {
        grants.set_visible(PlayerId(7), pos, false)?;
    }
    assert_eq!(a.fetch_wildlife(Mode::Quic, &mut va, &both).await?, both);
    assert!(va.view().unwrap().actors.is_empty());
    let (_, denied) = sync_partition_with(&session, Mode::Quic, TICKET, &mut parts, &both).await?;
    assert_eq!(denied.no_access, both);
    assert!(parts.mirror().is_empty());
    assert!(a
        .fetch_scene(Mode::Quic, OpId(1), POS, None, &blocks, None)
        .await
        .is_err());
    auth.tick()?;
    for pos in both {
        grants.set_visible(PlayerId(7), pos, true)?;
    }
    // 已失效的场景回执不能在重新授权后泄漏旧位置。
    assert!(a
        .fetch_scene(Mode::Tcp, OpId(1), POS, None, &blocks, None)
        .await
        .is_err());
    a.fetch_wildlife(Mode::Tcp, &mut va, &both).await?;
    assert_eq!(va.view().unwrap().actors[0].pos_mm[0], 16090);
    let tcp = Session::new(addr, trust.clone());
    let (_, restored) = sync_partition_with(&tcp, Mode::Tcp, TICKET, &mut parts, &both).await?;
    assert_eq!(restored.current, both);
    assert_eq!(parts.mirror().get(id).unwrap().pose.pos_mm[0], 16090);
    auth.save_at_boundary(&dir)?;
    handle.abort();
    let restart = AuthorityService::open(cfg)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Tcp, &identity)
        .await?
        .with_authority(restart.clone());
    let client = LiveClient::new(server.local_addr(), trust, TICKET);
    let task = tokio::spawn(server.run());
    let mut restored = WildlifeClient::default();
    client
        .fetch_wildlife(Mode::Tcp, &mut restored, &both)
        .await?;
    assert_eq!(restored.view().unwrap().actors, va.view().unwrap().actors);
    assert_eq!(restored.view().unwrap().env, va.view().unwrap().env);
    restart.tick()?;
    client
        .fetch_wildlife(Mode::Tcp, &mut restored, &both)
        .await?;
    assert_eq!(restored.view().unwrap().actors[0].pos_mm[0], 16140);
    task.abort();
    Ok(())
}
