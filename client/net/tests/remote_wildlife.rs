//! 真实后台会话到无窗口游戏帧：保留旧域实体、空闲不推进、撤权清场。
use glam::Vec3;
use mw_net::{Mode, NetSession, PlayerId, RemoteChunkSource, RemoteConfig, SessionEvent, Trust};
use mw_network::{
    authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService},
    identity::Identity,
    Server,
};
use mw_play::{PackConfig, RemoteActor, RemoteDrop, VoxelGame};
use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta};
use mw_scene::voxel::models::Models;
use mw_world::{BlockRegistry, Chunk, ChunkPos, LocalPos};
use std::time::{Duration, Instant};

const POS: ChunkPos = ChunkPos::new(0, 0, 0);

fn consume(game: &mut VoxelGame, session: &NetSession, ready: impl Fn(&VoxelGame) -> bool) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(10) {
        for ev in session.poll_events() {
            match ev {
                SessionEvent::ChunkUpdated {
                    pos,
                    revision,
                    chunk,
                    drops,
                    spectacles: _,
                } => game.apply_remote_scene(
                    pos,
                    revision,
                    chunk,
                    drops.into_iter().map(|d| RemoteDrop {
                        id: d.id,
                        pos_mm: d.pos_mm,
                        local_pos_mm: d.local_pos_mm,
                        dim: d.dim,
                        space_id: d.space_id,
                        frame: d.frame,
                        time_ms: d.time_ms,
                        version: d.version,
                        count: d.count,
                        item: d.item,
                    }),
                ),
                SessionEvent::ChunkRevoked { pos } => game.revoke_remote_scene(pos),
                SessionEvent::Wildlife(v) => game.apply_remote_wildlife(
                    v.serial,
                    v.revision,
                    v.env,
                    v.actors.into_iter().map(|a| RemoteActor {
                        id: a.id,
                        kind: a.kind,
                        pos_mm: a.pos_mm,
                        vel_mm_s: a.vel_mm_s,
                        yaw_mdeg: a.yaw_mdeg,
                        hurt_seq: a.hurt_seq,
                    }),
                ),
                _ => {}
            }
        }
        if ready(game) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("missing remote scene transition")
}

#[test]
fn worker_forwards_scene_and_world_state_without_simulating_or_picking_up() {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join("live");
    let models = Models::default();
    let (source, requests) = RemoteChunkSource::pair();
    let mut game = VoxelGame::open_remote(
        &models,
        source.clone(),
        Vec3::new(2., 4., 2.),
        Default::default(),
        PackConfig::sandbox_only(),
    )
    .unwrap();
    let actor = {
        let mut local = VoxelGame::open_with_packs(
            &models,
            Some(home.path().join("solo")),
            7,
            Default::default(),
            Default::default(),
            PackConfig::sandbox_only(),
        )
        .unwrap();
        let actor = local.spawn_wanderer_at([2., 4., 2.]);
        assert!(local.drop_by_key([2., 4., 2.], "stone", 5));
        local.set_weather("rain").unwrap();
        local.save().unwrap();
        let mut meta = WorldMeta::default();
        let items = local.items();
        meta.records.insert(
            "items.names".into(),
            items
                .ids()
                .map(|id| format!("base:{}", items.get(id).key))
                .collect::<Vec<_>>()
                .join(","),
        );
        let mut store = DirStore::create(&dir, game.registry(), meta).unwrap();
        let mut floor = Chunk::default();
        floor.set(
            LocalPos::new(2, 3, 2),
            game.registry().lookup("base:stone").unwrap(),
        );
        store.put(POS, &floor);
        local
            .with_save_store(|old| {
                for domain in [
                    "actors",
                    "actor_clock",
                    "actor_names",
                    "drops",
                    "environment",
                ] {
                    let bytes = old.read_state(domain).unwrap().unwrap();
                    store.write_state(domain, &bytes).unwrap();
                }
            })
            .unwrap();
        store.flush().unwrap();
        actor
    };
    let key = [21; 32];
    let mut grants = AuthorityGrants::new();
    grants
        .grant(hash_ticket(&key), PlayerId(1), 1, POS)
        .unwrap();
    let bus = AuthorityService::open(AuthorityConfig::new(&dir, grants.clone())).unwrap();
    let id = Identity::load_or_create(&home.path().join("cert")).unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    let server = rt
        .block_on(Server::bind("127.0.0.1:0".parse().unwrap(), Mode::Tcp, &id))
        .unwrap()
        .with_authority(bus.clone());
    let cfg = RemoteConfig {
        expected_packs: mw_net::PackRequirements::empty(mw_net::ENGINE_VERSION),
        appearance_pack: None,
        addr: server.local_addr(),
        trust: Trust::Pinned(id.fingerprint()),
        ticket: key,
        mode: Mode::Tcp,
    };
    let task = rt.spawn(server.run());
    let session = NetSession::connect_with_source(cfg, game.registry_arc(), source, requests);
    session.set_loaded_chunks(vec![POS]);
    consume(&mut game, &session, |g| {
        g.active_actor_count() == 1 && g.loose_items().count() == 1
    });
    let sky = game.environment_view();
    assert_eq!(sky.weather, "base:rain");
    let before = game.actor_record(actor).unwrap();
    let dropped = *game.loose_items().next().unwrap();
    assert_eq!(dropped.count, 5);
    assert_eq!(dropped.item, game.items().id("stone").unwrap().0);
    assert!(!game.drop_by_key([2., 4., 2.], "stone", 5));
    assert!(game.set_weather("clear").is_err());
    assert!(game.step_actors_ms(1000).is_empty());
    game.frame(&Default::default(), 0.25);
    assert_eq!(game.environment_view(), sky);
    assert_eq!(game.actor_record(actor), Some(before));
    assert_eq!(game.loose_items().next(), Some(&dropped));
    bus.tick().unwrap();
    consume(&mut game, &session, |g| g.environment_view().sim_ms == 50);
    assert_ne!(game.actor_record(actor).unwrap().pose, before.pose);
    grants.set_visible(PlayerId(1), POS, false).unwrap();
    consume(&mut game, &session, |g| {
        g.active_actor_count() == 0 && g.loose_items().count() == 0
    });
    session.disconnect();
    task.abort();
}
