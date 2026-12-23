//! 端到端联机移动验收：150 ms RTT 模拟网络下，脚本跳上一格台阶并走下二格边缘，纠正次数为 0。
use glam::{Vec2, Vec3};
use mw_net::{Mode, PlayerId, PlayerPose, RemoteChunkSource, RemoteConfig, SessionEvent, Trust};
use mw_network::{
    authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService},
    identity::Identity,
    netsim, Server,
};
use mw_play::{PackConfig, VoxelGame};
use mw_player::{FrameInput, MoveInput};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_scene::voxel::models::Models;
use mw_world::{BlockRegistry, Chunk, ChunkPos, LocalPos};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

const FLOOR: i32 = 4;
const TICKET: [u8; 32] = [61; 32];
const FRAME: Duration = Duration::from_millis(16);

/// 构造平地 + 一格台阶（x=4..=6, y=FLOOR）+ 两格落差（x=7..=12, y=FLOOR-2）。
fn stepped_chunks(registry: &mw_world::Registry) -> BTreeMap<ChunkPos, Chunk> {
    let stone = registry.lookup("base:stone").unwrap();
    let mut chunks: BTreeMap<ChunkPos, Chunk> = BTreeMap::new();
    for cx in -1..=1 {
        for cz in -1..=1 {
            chunks.entry(ChunkPos::new(cx, 0, cz)).or_default();
        }
    }
    let set = |chunks: &mut BTreeMap<ChunkPos, Chunk>, x: i32, y: i32, z: i32| {
        let pos = mw_world::BlockPos::new(x, y, z);
        chunks.entry(pos.chunk()).or_default().set(
            LocalPos::new(pos.local().x, pos.local().y, pos.local().z),
            stone,
        );
    };
    for x in 0..=15 {
        for z in 0..=10 {
            set(&mut chunks, x, FLOOR - 2, z);
            if x <= 6 {
                set(&mut chunks, x, FLOOR - 1, z);
            }
            if (4..=6).contains(&x) {
                set(&mut chunks, x, FLOOR, z);
            }
        }
    }
    chunks
}

#[test]
fn jump_step_and_walk_off_ledge_under_150ms_rtt_has_zero_corrections() {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join("world");
    let cert = home.path().join("cert");
    let probe = RemoteChunkSource::pair().0;
    let blocks = VoxelGame::open_remote(
        &Models::default(),
        probe,
        Vec3::ZERO,
        Default::default(),
        PackConfig::default(),
    )
    .unwrap();
    let terrain = stepped_chunks(blocks.registry());
    let meta = WorldMeta {
        spawn: Some([2, i64::from(FLOOR), 5]),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(&dir, blocks.registry(), meta).unwrap();
    store.begin_batch();
    for (pos, chunk) in &terrain {
        store.put(*pos, chunk);
    }
    store.flush().unwrap();
    drop(store);

    let mut grants = AuthorityGrants::new();
    for &cp in terrain.keys() {
        grants
            .grant(hash_ticket(&TICKET), PlayerId(1), 1, cp)
            .unwrap();
    }
    let bus = AuthorityService::open(AuthorityConfig::new(&dir, grants)).unwrap();
    let id = Identity::load_or_create(&cert).unwrap();
    let fp = id.fingerprint();
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let line = netsim::Line {
        rtt_ms: 150,
        loss: 0.0,
        server_up_mbps: 0.0,
        client_up_mbps: 0.0,
    };
    let (proxy, server_task) = rt.block_on(async {
        let server = Server::bind("127.0.0.1:0".parse().unwrap(), Mode::Quic, &id)
            .await
            .unwrap()
            .with_authority(bus.clone());
        let addr = server.local_addr();
        let task = tokio::spawn(server.run());
        bus.spawn_ticker(Duration::from_millis(50));
        let proxy = netsim::udp(addr, line).await.unwrap();
        (proxy, task)
    });

    let (source, requests) = RemoteChunkSource::pair();
    let cfg = RemoteConfig {
        expected_packs: mw_net::PackRequirements::empty(mw_net::ENGINE_VERSION),
        appearance_pack: None,
        addr: proxy.addr,
        trust: Trust::Pinned(fp),
        ticket: TICKET,
        mode: Mode::Quic,
    };
    let packs = PackConfig {
        enable_factory: false,
        enable_vault: false,
        ..Default::default()
    };
    let mut game = VoxelGame::open_remote(
        &Models::default(),
        source.clone(),
        Vec3::ZERO,
        Default::default(),
        packs,
    )
    .unwrap();
    let session =
        mw_net::NetSession::connect_with_source(cfg, game.registry_arc(), source, requests);

    let mut ready = false;
    let mut corrections = 0usize;
    let mut replies = 0usize;
    let mut climbed = false;
    let mut dropped = false;
    let mut started: Option<Instant> = None;
    let mut last = Instant::now();
    let mut synced = Instant::now();
    let opened = Instant::now();
    let mut yaw_set = false;
    let mut frames = 0usize;
    let mut settled_after_drop: Option<Instant> = None;

    while settled_after_drop.is_none_or(|t| t.elapsed() < Duration::from_millis(600)) {
        assert!(
            opened.elapsed() < Duration::from_secs(20),
            "timeout: ready={ready} climbed={climbed} dropped={dropped} pos={:?}",
            game.player().body.pos
        );
        for ev in session.poll_events() {
            match ev {
                SessionEvent::Spawn { feet } => game.apply_remote_spawn(feet),
                SessionEvent::ChunkUpdated { pos, chunk, .. } => {
                    game.apply_remote_chunk(pos, chunk)
                }
                SessionEvent::ChunkRevoked { pos } => game.revoke_remote_scene(pos),
                SessionEvent::Presence { correction, .. } => {
                    replies += 1;
                    if let Some(c) = correction {
                        corrections += 1;
                        let feet = game.replay_walk(c.pose.feet, &c.after);
                        session.retrace(&feet);
                    }
                }
                _ => {}
            }
        }
        let dt = last.elapsed().as_secs_f32().min(0.05);
        last = Instant::now();
        ready = game.remote_ready() && game.block(mw_world::BlockPos::new(5, FLOOR, 5)).is_some();
        let mut input = FrameInput::default();
        if ready {
            if !yaw_set {
                // 朝 +X 方向（yaw=0 朝 -Z，右转为正，故 +X 为 +PI/2）。
                let dx = (std::f32::consts::FRAC_PI_2 - game.player().look.yaw)
                    / game.player().cfg.sensitivity;
                input.mouse_delta = Vec2::new(dx, 0.0);
                yaw_set = true;
            }
            started.get_or_insert_with(Instant::now);
            frames += 1;
            let pos = game.player().body.pos;
            if pos.x >= 4.5 && pos.y >= f64::from(FLOOR) + 0.99 {
                climbed = true;
            }
            if climbed && pos.x >= 7.5 && pos.y <= f64::from(FLOOR) - 0.95 {
                dropped = true;
                settled_after_drop.get_or_insert_with(Instant::now);
            }
            input.movement = MoveInput {
                forward: if dropped { 0.0 } else { 1.0 },
                jump: !climbed && pos.x >= 2.8 && pos.x <= 4.3,
                ..Default::default()
            };
        }
        game.frame(&input, dt);
        if game.remote_ready() {
            let player = game.player();
            session.set_pose(Some(PlayerPose {
                feet: player.body.pos.as_vec3().to_array(),
                yaw: player.look.yaw.rem_euclid(std::f32::consts::TAU),
                pitch: player.look.pitch,
                crouching: player.body.crouching,
                ..Default::default()
            }));
        } else {
            session.set_pose(None);
        }
        if synced.elapsed() >= Duration::from_millis(200) {
            synced = Instant::now();
            session.set_loaded_chunks(game.loaded_chunks());
        }
        std::thread::sleep(FRAME.saturating_sub(last.elapsed()));
    }

    assert!(climbed, "玩家应跳上一格台阶 (frames={frames})");
    assert!(dropped, "玩家应走下两格边缘 (frames={frames})");
    assert!(replies >= 2, "应收到服务端位姿回执");
    assert_eq!(corrections, 0, "150 ms RTT 下跳台阶和下边缘应零纠正");
    assert_eq!(bus.move_reject_counts().total(), 0);
    session.disconnect();
    server_task.abort();
    drop(proxy);
    drop(rt);
}
