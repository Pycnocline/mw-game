//! 后台联机工作线程：持有独立 `tokio` 运行时，调度状态机、区块同步与命令队列。

mod chat;
mod ops;
#[cfg(test)]
mod resync_tests;

mod actors;

use crate::{RemoteChunkSource, RemoteConfig, SessionEvent, SessionState, WorkerMsg};
use mw_network::authority::{AuthorityCommand, ChatKind, LiveClient};
use mw_network::sync::View;
use mw_session::{OpId, Outbox};
use mw_world::{BlockRegistry, ChunkPos};
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};
use tokio::sync::mpsc as tokio_mpsc;

const INITIAL_BACKOFF_MS: u64 = 500;
const MAX_BACKOFF_MS: u64 = 8_000;
const SYNC_INTERVAL: Duration = Duration::from_millis(250);
const CHAT_POLL_INTERVAL: Duration = Duration::from_millis(200);
const ROSTER_INTERVAL: Duration = Duration::from_secs(1);
const CHUNK_COOLDOWN: Duration = Duration::from_secs(5);
const LOOP_TICK: Duration = Duration::from_millis(20);

struct Worker {
    cfg: RemoteConfig,
    client: LiveClient,
    actors: Option<actors::Actors>,
    blocks: Arc<dyn BlockRegistry + Send + Sync>,
    source: Arc<RemoteChunkSource>,
    event_tx: mpsc::Sender<SessionEvent>,
    outbox: Outbox,
    srv_outbox: Outbox,
    queued_cmds: VecDeque<AuthorityCommand>,
    queued_srv_cmds: VecDeque<String>,
    pending_chat: VecDeque<(u64, ChatKind, String)>,
    next_chat_id: u64,
    chat_cursor: u64,
    loaded: BTreeSet<ChunkPos>,
    pending_chunks: VecDeque<ChunkPos>,
    views: HashMap<ChunkPos, View>,
    cooldowns: HashMap<ChunkPos, Instant>,
    scene_op: u64,
    connected: bool,
    attempt: u32,
    backoff_ms: u64,
    next_retry_at: Option<Instant>,
    last_sync_at: Instant,
    last_chat_at: Instant,
    last_roster_at: Instant,
}

impl Worker {
    fn new(
        cfg: RemoteConfig,
        blocks: Arc<dyn BlockRegistry + Send + Sync>,
        source: Arc<RemoteChunkSource>,
        event_tx: mpsc::Sender<SessionEvent>,
    ) -> Self {
        let client = LiveClient::new(cfg.addr, cfg.trust.clone(), cfg.ticket);
        let past = Instant::now() - Duration::from_secs(10);
        Self {
            cfg,
            client,
            actors: None,
            blocks,
            source,
            event_tx,
            outbox: Outbox::new(),
            srv_outbox: Outbox::new(),
            queued_cmds: VecDeque::new(),
            queued_srv_cmds: VecDeque::new(),
            pending_chat: VecDeque::new(),
            next_chat_id: 1,
            chat_cursor: 0,
            loaded: BTreeSet::new(),
            pending_chunks: VecDeque::new(),
            views: HashMap::new(),
            cooldowns: HashMap::new(),
            scene_op: 0,
            connected: false,
            attempt: 0,
            backoff_ms: INITIAL_BACKOFF_MS,
            next_retry_at: Some(Instant::now()),
            last_sync_at: past,
            last_chat_at: past,
            last_roster_at: past,
        }
    }

    fn emit(&self, ev: SessionEvent) {
        let _ = self.event_tx.send(ev);
    }

    fn next_scene_op(&mut self) -> OpId {
        self.scene_op = self.scene_op.saturating_add(1).max(1);
        OpId(self.scene_op)
    }

    fn handle_msg(&mut self, msg: WorkerMsg) -> bool {
        match msg {
            WorkerMsg::Disconnect => {
                self.actors = None;
                self.connected = false;
                self.outbox.pause();
                self.srv_outbox.pause();
                self.source.clear_cache();
                self.emit(SessionEvent::StateChanged(SessionState::Disconnected {
                    reason: "disconnected".to_owned(),
                }));
                return false;
            }
            WorkerMsg::Reconnect => {
                self.reset_actors();
                self.connected = false;
                self.outbox.pause();
                self.srv_outbox.pause();
                self.attempt = 0;
                self.backoff_ms = INITIAL_BACKOFF_MS;
                self.next_retry_at = Some(Instant::now());
                self.cooldowns.clear();
                self.emit(SessionEvent::StateChanged(SessionState::Connecting));
            }
            WorkerMsg::SetLoadedChunks(chunks) => {
                self.loaded = chunks.into_iter().collect();
            }
            WorkerMsg::EnableActors(max_chunks, local_kinds, chunks, feed) => {
                self.actors = None;
                self.actors = Some(actors::Actors::new(max_chunks, local_kinds, chunks, feed));
            }
            WorkerMsg::SetActorChunks(chunks) => {
                if let Some(actors) = &mut self.actors {
                    actors.set_chunks(chunks);
                }
            }
            WorkerMsg::DisableActors => self.actors = None,
            WorkerMsg::SendCmd(cmd) => self.queued_cmds.push_back(cmd.into_authority()),
            WorkerMsg::SendChat { kind, text } => self.enqueue_chat(kind, text),
            WorkerMsg::SendServerCmd(line) => self.queued_srv_cmds.push_back(line),
        }
        true
    }
}

pub(crate) fn run(
    cfg: RemoteConfig,
    blocks: Arc<dyn BlockRegistry + Send + Sync>,
    source: Arc<RemoteChunkSource>,
    mut req_rx: tokio_mpsc::UnboundedReceiver<ChunkPos>,
    mut cmd_rx: tokio_mpsc::UnboundedReceiver<WorkerMsg>,
    event_tx: mpsc::Sender<SessionEvent>,
) {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        let _ = event_tx.send(SessionEvent::StateChanged(SessionState::Disconnected {
            reason: "failed to create async runtime".to_owned(),
        }));
        return;
    };
    rt.block_on(async move {
        let mut w = Worker::new(cfg, blocks, source, event_tx);
        w.emit(SessionEvent::StateChanged(SessionState::Connecting));
        loop {
            while let Ok(msg) = cmd_rx.try_recv() {
                if !w.handle_msg(msg) {
                    return;
                }
            }
            while let Ok(pos) = req_rx.try_recv() {
                if !w.pending_chunks.contains(&pos) {
                    w.pending_chunks.push_back(pos);
                }
            }
            if !w.connected {
                if let Some(at) = w.next_retry_at {
                    if Instant::now() >= at {
                        w.try_connect().await;
                    }
                }
            } else {
                w.flush_queued_cmds().await;
                if w.connected {
                    w.flush_srv_cmds().await;
                }
                if w.connected {
                    w.flush_chat().await;
                }
                if w.connected {
                    w.sync_chunks().await;
                }
                if w.chat_poll_due() {
                    w.poll_chat().await;
                }
                if w.connected && w.last_roster_at.elapsed() >= ROSTER_INTERVAL {
                    w.poll_roster().await;
                }
            }
            tokio::time::sleep(LOOP_TICK).await;
        }
    });
}
