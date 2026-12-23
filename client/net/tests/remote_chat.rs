//! 两个真实会话经不同传输互聊、互见，覆盖重复命令及传送后重新等待碰撞区块。

use mw_net::{Mode, NetSession, OpId, PlayerId, PlayerPose, RemoteConfig, SessionEvent, Trust};
use mw_network::{
    authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, LiveClient},
    identity::Identity,
    Server,
};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::{
    fmt::Write,
    sync::Arc,
    time::{Duration, Instant},
};

fn ticket_hex(id: u8) -> String {
    let mut key = String::new();
    for byte in hash_ticket(&[id; 32]) {
        write!(key, "{byte:02x}").unwrap();
    }
    key
}

#[derive(Default)]
struct Seen {
    lines: Vec<(PlayerId, String)>,
    feedback: Vec<bool>,
}

impl Seen {
    fn read(&mut self, session: &NetSession) {
        for event in session.poll_events() {
            match event {
                SessionEvent::ChatMessage { sender, text, .. } => self.lines.push((sender, text)),
                SessionEvent::ServerCommandResult { ok, .. } => self.feedback.push(ok),
                _ => {}
            }
        }
    }
}

struct Room {
    duplicate: LiveClient,
    auth: Arc<AuthorityService>,
    registry: Arc<Registry>,
    stone: BlockId,
    task: tokio::task::AbortHandle,
    rt: tokio::runtime::Runtime,
    _home: tempfile::TempDir,
}

fn pair() -> (NetSession, NetSession, Room) {
    let home = tempfile::tempdir().unwrap();
    let root = home.path();
    let mut registry = Registry::new();
    let stone = registry.register(BlockDef::solid("base:stone", 1)).unwrap();
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(2, 1, 3), stone);
    chunk.set(LocalPos::new(10, 1, 3), stone);
    let mut store = DirStore::create(root.join("save"), &registry, WorldMeta::default()).unwrap();
    store.put(ChunkPos::new(0, 0, 0), &chunk);
    store.flush().unwrap();
    drop(store);
    let access = format!(
        "revision 1\n{} 7 1 0 0 0\n{} 8 1 0 0 0\nallow 7 setblock\nallow 7 tp\nname 7 林间\nname 8 岩石\n",
        ticket_hex(7),
        ticket_hex(8)
    );
    std::fs::write(root.join("access"), access).unwrap();
    let (_, grants) = AuthorityGrants::from_access_file(&root.join("access")).unwrap();
    let auth = AuthorityService::open(AuthorityConfig::new(root.join("save"), grants)).unwrap();
    let id = Identity::load_or_create(&root.join("id")).unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    let server = rt
        .block_on(Server::bind(
            "127.0.0.1:0".parse().unwrap(),
            Mode::Auto,
            &id,
        ))
        .unwrap()
        .with_authority(auth.clone());
    let addr = server.local_addr();
    let task = rt.spawn(server.run());
    let registry = Arc::new(registry);
    let join = |ticket, mode| {
        NetSession::connect(
            RemoteConfig {
                expected_packs: mw_net::PackRequirements::empty(mw_net::ENGINE_VERSION),
                appearance_pack: None,
                addr,
                mode,
                ticket: [ticket; 32],
                trust: Trust::Pinned(id.fingerprint()),
            },
            registry.clone(),
        )
    };
    let a = join(7, Mode::Quic);
    let b = join(8, Mode::Tcp);
    let duplicate = LiveClient::new(addr, Trust::Pinned(id.fingerprint()), [7; 32]);
    let room = Room {
        duplicate,
        auth,
        registry,
        stone,
        task: task.abort_handle(),
        rt,
        _home: home,
    };
    (a, b, room)
}

#[test]
fn two_clients_exchange_chat_and_commands_remain_private() {
    let (a, b, room) = pair();
    report_spawn(&a, 0.5);
    report_spawn(&b, 0.2);
    a.send_chat("山脚见");
    b.send_chat("好");
    let cmd = "/setblock 3 1 1 stone";
    a.send_server_command(cmd);
    b.send_server_command("/setblock 5 1 1 stone");
    let (mut a_seen, mut b_seen) = (Seen::default(), Seen::default());
    wait_for("两端的聊天与指令结果", || {
        a_seen.read(&a);
        b_seen.read(&b);
        a_seen.lines.len() >= 2
            && b_seen.lines.len() >= 2
            && !a_seen.feedback.is_empty()
            && !b_seen.feedback.is_empty()
    });
    assert_eq!(a_seen.lines, b_seen.lines);
    assert_eq!(a_seen.lines.len(), 2);
    assert!(a_seen.lines.contains(&(PlayerId(7), "山脚见".into())));
    assert!(a_seen.lines.contains(&(PlayerId(8), "好".into())));
    assert_eq!(a_seen.feedback, vec![true]);
    assert_eq!(b_seen.feedback, vec![false]);
    assert_eq!(room.auth.placements().unwrap(), 1);
    room.rt.block_on(async {
        let duplicate = &room.duplicate;
        let spawn = duplicate.fetch_spawn(Mode::Tcp).await.unwrap();
        assert_eq!(spawn.server_commands, OpId(1));
        duplicate
            .submit_server_command(Mode::Tcp, spawn.server_commands, cmd)
            .await
            .unwrap();
        let (_, _, view) = duplicate
            .fetch_scene(
                Mode::Tcp,
                OpId(100),
                ChunkPos::new(0, 0, 0),
                None,
                &*room.registry,
                None,
            )
            .await
            .unwrap();
        assert_eq!(view.scene().chunk.get(LocalPos::new(3, 1, 1)), room.stone);
        assert_eq!(
            view.scene().chunk.get(LocalPos::new(5, 1, 1)),
            mw_world::AIR
        );
    });
    assert_eq!(room.auth.placements().unwrap(), 1);
    a.disconnect();
    b.disconnect();
    room.task.abort();
}

fn wait_for(what: &str, mut check: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(15);
    while !check() {
        assert!(Instant::now() < deadline, "等待超时：{what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn report_spawn(session: &NetSession, yaw: f32) -> PlayerPose {
    let mut feet = None;
    let mut loaded = false;
    wait_for("入场位置及碰撞区块", || {
        for event in session.poll_events() {
            match event {
                SessionEvent::Spawn { feet: pos } => feet = Some(pos),
                SessionEvent::ChunkUpdated { pos, .. } => loaded |= pos == ChunkPos::new(0, 0, 0),
                _ => {}
            }
        }
        feet.is_some() && loaded
    });
    let pose = PlayerPose {
        feet: feet.unwrap(),
        yaw,
        pitch: 0.25,
        aboard: None,
        lift: None,
        crouching: false,
    };
    assert_eq!(pose.feet, [2.5, 2., 3.5]);
    session.set_pose(Some(pose));
    pose
}

fn wait_for_peer(session: &NetSession, id: u64, name: &str, pose: PlayerPose) {
    let expected = vec![mw_net::VisiblePlayer {
        id,
        name: name.into(),
        pose,
    }];
    wait_for("同伴的姓名和位姿", || {
        session.poll_events().into_iter().any(|event| {
            matches!(event, SessionEvent::Presence { players, correction: None, .. } if players == expected)
        })
    });
}

#[test]
fn teleport_keeps_presence_while_waiting_for_collision_and_disconnect_removes_it() {
    let (a, b, room) = pair();
    let before = report_spawn(&a, 0.75);
    let peer = report_spawn(&b, 5.75);
    wait_for_peer(&b, 7, "林间", before);
    wait_for_peer(&a, 8, "岩石", peer);

    let target = [10.5, 2., 3.5];
    a.send_server_command("/tp 10.5 2 3.5");
    // 暂缓主线程收取新出生点。旧帧仍在上报，不能把传送撤回或触发纠正。
    let arrival = PlayerPose {
        feet: target,
        ..before
    };
    wait_for_peer(&b, 7, "林间", arrival);
    std::thread::sleep(Duration::from_millis(150));
    let (mut spawned, mut confirmed, mut loaded) = (false, false, false);
    wait_for("传送确认及新碰撞快照", || {
        for event in a.poll_events() {
            match event {
                SessionEvent::Spawn { feet } => {
                    assert_eq!(feet, target);
                    a.set_pose(None);
                    spawned = true;
                }
                SessionEvent::ServerCommandResult { ok, .. } => {
                    assert!(ok);
                    confirmed = true;
                }
                SessionEvent::ChunkUpdated { pos, .. } if spawned => {
                    loaded |= pos == ChunkPos::new(0, 0, 0);
                }
                SessionEvent::Presence { correction, .. } => {
                    // 校正可能先于出生点到达，但只会指向传送的目的地。
                    assert!(correction.is_none_or(|c| c.pose.feet == target && c.after.is_empty()))
                }
                _ => {}
            }
        }
        spawned && confirmed && loaded
    });

    // 模拟网格与碰撞安装跨过多个心跳。重新上报时转身，确保读到的是新输入。
    std::thread::sleep(Duration::from_millis(200));
    let after = PlayerPose {
        yaw: 1.5,
        ..arrival
    };
    a.set_pose(Some(after));
    wait_for("暂停后仍使用传送位置", || {
        let mut turned = false;
        // 宿主每帧都收事件：传送后的新校正号由它带给会话。
        a.poll_events();
        for event in b.poll_events() {
            if let SessionEvent::Presence { players, .. } = event {
                assert_eq!(players.len(), 1, "等待碰撞期间不能离场");
                let player = &players[0];
                assert_eq!((player.id, player.name.as_str()), (7, "林间"));
                assert_eq!(player.pose.feet, target);
                turned |= player.pose == after;
            }
        }
        turned
    });
    a.disconnect();
    let left = Instant::now();
    wait_for("主动离场", || {
        b.poll_events().into_iter().any(
            |event| matches!(event, SessionEvent::Presence { players, .. } if players.is_empty()),
        )
    });
    assert!(
        left.elapsed() < Duration::from_millis(3500),
        "不应等租约到期"
    );
    b.disconnect();
    room.task.abort();
}
