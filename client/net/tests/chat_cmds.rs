//! `NetSession` 双端聊天广播与服务端斜杠命令收发集成测试。

use mw_net::{Mode, NetSession, PlayerId, RemoteConfig, SessionEvent, SessionState, Trust};
use mw_network::{
    authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm},
    identity::Identity,
    Server,
};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_world::{BlockDef, BlockId, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

const TICKET_A: [u8; 32] = [31; 32];
const TICKET_B: [u8; 32] = [32; 32];
const POS: ChunkPos = ChunkPos::new(0, 0, 0);

fn create_save(dir: &Path) -> Arc<dyn BlockRegistry + Send + Sync> {
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    let mut store = DirStore::create(dir, &blocks, WorldMeta::default()).unwrap();
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(0, 0, 0), BlockId(1));
    store.put(POS, &chunk);
    store.flush().unwrap();
    Arc::new(blocks)
}

fn wait_for<F>(session: &NetSession, timeout: Duration, mut pred: F)
where
    F: FnMut(&SessionEvent) -> bool,
{
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        for ev in session.poll_events() {
            if pred(&ev) {
                return;
            }
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    panic!("timed out waiting for session event");
}

#[test]
fn net_session_chat_and_server_command_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let save_dir = dir.path().join("save");
    let blocks = create_save(&save_dir);
    let id = Identity::load_or_create(&dir.path().join("id")).unwrap();
    let trust = Trust::Pinned(id.fingerprint());

    let mut grants = AuthorityGrants::new();
    grants
        .grant(hash_ticket(&TICKET_A), PlayerId(1), 1, POS)
        .unwrap();
    grants
        .grant(hash_ticket(&TICKET_B), PlayerId(2), 1, POS)
        .unwrap();
    grants.grant_command(PlayerId(2), CommandPerm::SetBlock);

    let rt = tokio::runtime::Runtime::new().unwrap();
    let (addr, auth, server_task) = rt.block_on(async {
        let auth = AuthorityService::open(AuthorityConfig::new(&save_dir, grants)).unwrap();
        let server = Server::bind("127.0.0.1:0".parse().unwrap(), Mode::Auto, &id)
            .await
            .unwrap()
            .with_authority(auth.clone());
        let addr = server.local_addr();
        let task = tokio::spawn(server.run());
        (addr, auth, task)
    });

    let alice = NetSession::connect(
        RemoteConfig {
            addr,
            trust: trust.clone(),
            ticket: TICKET_A,
            mode: Mode::Quic,
            expected_packs: mw_net::PackRequirements::empty(mw_net::ENGINE_VERSION),
            appearance_pack: None,
        },
        Arc::clone(&blocks),
    );
    let bob = NetSession::connect(
        RemoteConfig {
            addr,
            trust,
            ticket: TICKET_B,
            mode: Mode::Tcp,
            expected_packs: mw_net::PackRequirements::empty(mw_net::ENGINE_VERSION),
            appearance_pack: None,
        },
        blocks,
    );

    wait_for(&alice, Duration::from_secs(5), |ev| {
        matches!(
            ev,
            SessionEvent::StateChanged(SessionState::Connected { .. })
        )
    });
    wait_for(&bob, Duration::from_secs(5), |ev| {
        matches!(
            ev,
            SessionEvent::StateChanged(SessionState::Connected { .. })
        )
    });

    alice.send_chat("hello bob");
    wait_for(&bob, Duration::from_secs(5), |ev| {
        matches!(
            ev,
            SessionEvent::ChatMessage { sender, text, .. }
            if *sender == PlayerId(1) && text == "hello bob"
        )
    });

    alice.send_server_command("/setblock 3 3 3 base:stone");
    wait_for(&alice, Duration::from_secs(5), |ev| {
        matches!(ev, SessionEvent::ServerCommandResult { ok: false, .. })
    });
    assert_eq!(auth.placements().unwrap(), 0);

    bob.send_server_command("/setblock 3 3 3 base:stone");
    wait_for(&bob, Duration::from_secs(5), |ev| {
        matches!(ev, SessionEvent::ServerCommandResult { ok: true, .. })
    });
    assert_eq!(auth.placements().unwrap(), 1);

    alice.disconnect();
    bob.disconnect();
    server_task.abort();
}
