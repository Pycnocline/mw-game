//! 不开端口也能进世界：客户端直接连本进程里的权威服务，挖一格要能收到确认和新区块。
use mw_net::{
    LocalConfig, NetSession, PackRequirements, PlayerId, RemoteChunkSource, SessionCmd,
    SessionEvent, SessionState, Transport, ENGINE_VERSION,
};
use mw_network::authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_world::{BlockDef, Chunk, ChunkPos, LocalPos, Registry, AIR};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

const HOME: ChunkPos = ChunkPos { x: 0, y: 0, z: 0 };
const TICKET: [u8; 32] = [7; 32];

struct Rig {
    _home: tempfile::TempDir,
    auth: Arc<AuthorityService>,
    blocks: Arc<Registry>,
}

fn rig() -> Rig {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join("world");
    let mut blocks = Registry::new();
    let stone = blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    let mut store = DirStore::create(&dir, &blocks, WorldMeta::default()).unwrap();
    let mut floor = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            floor.set(LocalPos::new(x, 0, z), stone);
        }
    }
    store.put(HOME, &floor);
    store.flush().unwrap();
    drop(store);
    let mut grants = AuthorityGrants::new();
    grants
        .grant(hash_ticket(&TICKET), PlayerId(1), 1, HOME)
        .unwrap();
    let auth = AuthorityService::open(AuthorityConfig::new(dir, grants)).unwrap();
    Rig {
        _home: home,
        auth,
        blocks: Arc::new(blocks),
    }
}

fn join(rig: &Rig, ticket: [u8; 32]) -> NetSession {
    let cfg = LocalConfig {
        service: rig.auth.clone(),
        ticket,
        expected_packs: PackRequirements::empty(ENGINE_VERSION),
    };
    let (source, wanted) = RemoteChunkSource::pair();
    NetSession::connect_local(cfg, rig.blocks.clone(), source, wanted)
}

/// 收事件直到 `done` 说够了；超时即失败，并列出收到过什么。
fn wait(session: &NetSession, what: &str, mut done: impl FnMut(&SessionEvent) -> bool) {
    let start = Instant::now();
    let mut seen = Vec::new();
    while start.elapsed() < Duration::from_secs(10) {
        for event in session.poll_events() {
            if done(&event) {
                return;
            }
            seen.push(format!("{event:.0?}").chars().take(120).collect::<String>());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("没等到{what}，收到：{seen:#?}");
}

#[test]
fn joins_and_digs_without_opening_a_port() {
    let rig = rig();
    let session = join(&rig, TICKET);
    wait(&session, "进程内连接", |e| {
        matches!(
            e,
            SessionEvent::StateChanged(SessionState::Connected {
                transport: Transport::Local,
                ..
            })
        )
    });
    session.set_loaded_chunks(vec![HOME]);
    let sent = session.send(SessionCmd::BreakBlock { pos: [1, 0, 1] });
    let (mut acked, mut gone) = (false, false);
    wait(&session, "挖掉的方块", |e| {
        match e {
            SessionEvent::CommandAck { prediction, .. } => acked |= Some(*prediction) == sent,
            SessionEvent::ChunkUpdated { pos, chunk, .. } if *pos == HOME => {
                gone |= chunk.get(LocalPos::new(1, 0, 1)) == AIR;
            }
            _ => {}
        }
        acked && gone
    });
}

#[test]
fn an_unknown_ticket_gets_no_world() {
    let rig = rig();
    let session = join(&rig, [9; 32]);
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(1) {
        for event in session.poll_events() {
            assert!(
                !matches!(
                    event,
                    SessionEvent::Spawn { .. }
                        | SessionEvent::ChunkUpdated { .. }
                        | SessionEvent::StateChanged(SessionState::Connected { .. })
                ),
                "没登记的票据进了世界：{event:?}"
            );
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
