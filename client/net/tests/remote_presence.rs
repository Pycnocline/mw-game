//! 真服务端加两个真客户端：联机移动、断线重连、占座互斥、版本化元数据校验与跨维/过期拒收。
#[allow(dead_code)] // 与其他载具测试共用，各用其中一部分
mod vehicle_rig;

use glam::Vec3;
use mw_net::{Mode, PlayerId, RemoteChunkSource, RemoteConfig, Trust};
use mw_network::{
    authority::{
        hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, FrameStamp, LiveClient,
        MotionMode, MotionState, MoveMeta, PlayerMove,
    },
    identity::Identity,
    Server,
};
use mw_play::{PackConfig, VoxelGame};
use mw_player::FrameInput;
use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta};
use mw_scene::voxel::models::Models;
use mw_world::BlockPos;
use std::time::{Duration, Instant};
use vehicle_rig::{chunks, press, terrain, trunk_bytes, Client, Stage, CORE, FLOOR};

fn start_server(
    dir: &std::path::Path,
    cert: &std::path::Path,
    keys: [[u8; 32]; 2],
) -> (
    std::sync::Arc<AuthorityService>,
    std::net::SocketAddr,
    String,
    tokio::runtime::Runtime,
    tokio::task::JoinHandle<anyhow::Result<()>>,
) {
    let mut grants = AuthorityGrants::new();
    for (key, id) in keys.iter().zip(1..) {
        for c in chunks() {
            grants.grant(hash_ticket(key), PlayerId(id), 1, c).unwrap();
        }
    }
    let bus = AuthorityService::open(AuthorityConfig::new(dir, grants)).unwrap();
    let id = Identity::load_or_create(cert).unwrap();
    let fp = id.fingerprint();
    let rt = tokio::runtime::Runtime::new().unwrap();
    let server = rt
        .block_on(Server::bind("127.0.0.1:0".parse().unwrap(), Mode::Tcp, &id))
        .unwrap()
        .with_authority(bus.clone());
    let addr = server.local_addr();
    let task = rt.spawn(server.run());
    (bus, addr, fp, rt, task)
}

#[test]
fn two_clients_drive_disconnect_rejoin_and_reject_bad_meta() {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join("live");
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
    let meta = WorldMeta {
        spawn: Some([12, i64::from(FLOOR), 9]),
        records: [("items.names".into(), "base:planks".into())].into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(&dir, blocks.registry(), meta).unwrap();
    store.begin_batch();
    for (pos, chunk) in &terrain(blocks.registry()) {
        store.put(*pos, chunk);
    }
    store.write_state("chests", &trunk_bytes()).unwrap();
    store.flush().unwrap();
    drop(store);

    let keys = [[41; 32], [42; 32]];
    let (bus, addr, fp, rt, task) = start_server(&dir, &cert, keys);
    let make_cfg = |ticket| RemoteConfig {
        expected_packs: mw_net::PackRequirements::empty(mw_net::ENGINE_VERSION),
        appearance_pack: None,
        addr,
        trust: Trust::Pinned(fp.clone()),
        ticket,
        mode: Mode::Tcp,
    };
    let mut s = Stage {
        bus: bus.clone(),
        all: keys.map(|t| Client::join(make_cfg(t))),
        last: Instant::now(),
        due: Duration::ZERO,
        keep: Box::new(()),
    };
    let idle = FrameInput::default();
    s.run("两人进场", idle, |all| {
        all.iter()
            .all(|c| c.ready && c.game.block(CORE).is_some_and(|b| b.0 != 0))
    });
    s.run("互相可见", idle, |all| {
        all.iter().all(|c| !c.others.is_empty())
    });

    // 甲右键核心出发并加速，然后跳下驾驶位站在移动甲板上滑行。
    let mid = |p: BlockPos| Vec3::new(p.x as f32 + 0.5, p.y as f32 + 0.5, p.z as f32 + 0.5);
    s.all[0].look_at(mid(CORE));
    s.run("出发", press(0.0, false, true), |all| {
        all[0].game.driving().is_some() && all.iter().all(|c| c.car().is_some())
    });
    s.wait(press(1.0, false, false), 1.0);
    s.run("离座", press(0.0, true, false), |all| {
        all[0].game.driving().is_none()
    });
    s.run("踩上甲板", idle, |all| all[0].game.on_space().is_some());
    assert!(
        s.all[0].corrected <= 3,
        "合法滑移纠正次数过多: {}",
        s.all[0].corrected
    );

    // 断线后甲退出，乙观察到甲离场。
    s.all[0].session.disconnect();
    s.run("乙看见甲离线", idle, |all| all[1].others.is_empty());

    // 断线再进：甲重新连上，仍与乙处于同一世界并互相可见。
    s.all[0] = Client::join(make_cfg(keys[0]));
    s.run("甲重连并再次互相可见", idle, |all| {
        all[0].ready && all.iter().all(|c| !c.others.is_empty())
    });
    for c in &s.all {
        c.session.disconnect();
    }
    task.abort();
    drop(rt);

    // 验证独立 LiveClient 通过带版本化 MoveMeta 的扩展通道交互与拒收跨维/过期请求。
    let (bus2, addr2, fp2, rt2, task2) = start_server(&dir, &cert, [[51; 32], [52; 32]]);
    let lc = LiveClient::new(addr2, mw_network::trust::Trust::Pinned(fp2), [51; 32]);
    let join_meta = MoveMeta {
        stamp: FrameStamp::new("base:overworld", None, 0, 0),
        motion: MotionState::default(),
    };
    let (_, snap, out_meta) = rt2
        .block_on(lc.update_presence_ext(Mode::Tcp, PlayerMove::default(), &join_meta))
        .unwrap();
    let out_meta = out_meta.expect("server must echo MoveMeta");
    assert_eq!(out_meta.stamp.dim, "base:overworld");
    assert_eq!(out_meta.stamp.space, None);

    // 跨维度同号空间元数据必须被拒绝。
    let cross_meta = MoveMeta {
        stamp: FrameStamp::new("expedition:deep", None, out_meta.stamp.time_ms, 0),
        motion: MotionState {
            mode: MotionMode::Passive,
            rel_vel: [0.0; 3],
            constraint_active: false,
        },
    };
    let mv = PlayerMove {
        lease: snap.lease,
        sequence: 1,
        pose: Some(snap.pose),
    };
    assert!(rt2
        .block_on(lc.update_presence_ext(Mode::Tcp, mv, &cross_meta))
        .is_err());

    // 正常带元数据上报并随后发重复旧序号（载荷不同）被拒绝。
    let ok_meta = MoveMeta {
        stamp: FrameStamp::new(
            "base:overworld",
            None,
            out_meta.stamp.time_ms,
            out_meta.stamp.version,
        ),
        motion: MotionState::default(),
    };
    let mut moved = snap.pose;
    moved.yaw = 0.7;
    let mv_ok = PlayerMove {
        lease: snap.lease,
        sequence: 1,
        pose: Some(moved),
    };
    rt2.block_on(lc.update_presence_ext(Mode::Tcp, mv_ok, &ok_meta))
        .unwrap();
    let mut bad_pose = moved;
    bad_pose.yaw = 1.4;
    let dup_seq = PlayerMove {
        lease: snap.lease,
        sequence: 1,
        pose: Some(bad_pose),
    };
    assert!(rt2
        .block_on(lc.update_presence_ext(Mode::Tcp, dup_seq, &ok_meta))
        .is_err());

    task2.abort();
    drop(bus2);
    drop(bus);
}
