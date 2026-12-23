//! 一个新建的小世界加本地宿主和会话，按桌面端的收发方式驱动。
use mw_local_host::{HostConfig, LocalHost, Problem};
use mw_net::{NetSession, PlayerPose, PredictionId, RemoteChunkSource, SessionCmd};
use mw_net::{SessionEvent, SessionState};
use mw_save::StateStore;
use mw_world::{BlockDef, BlockId, BlockPos, Registry};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// 建一个新世界并交给本地宿主。
pub fn new_world(root: &Path, name: &str, seed: i64) -> PathBuf {
    let dir = root.join(name);
    mw_network::authority::create_world(&dir, seed).unwrap();
    mw_local_host::mark_hosted(&dir).unwrap();
    // 场地靠 `/setblock` 改方块。
    mw_local_host::save_cheats(&dir, true).unwrap();
    dir
}

fn blocks(dir: &Path) -> Registry {
    let mut blocks = Registry::new();
    for name in mw_save::read_world_meta(dir).unwrap().names.names() {
        if name != "base:air" {
            blocks.register(BlockDef::solid(name, 1)).unwrap();
        }
    }
    blocks
}

pub struct Yard {
    pub host: LocalHost,
    pub session: NetSession,
    blocks: Arc<Registry>,
    seen: BTreeMap<BlockPos, String>,
    /// 出生点旁边、玩家够得着的一格。
    pub at: BlockPos,
    waiting: BTreeSet<PredictionId>,
    /// 连上之后又变过的连接状态，正常应当一直为空。
    pub upsets: Vec<SessionState>,
    connected: bool,
}

impl Yard {
    pub fn open(cfg: HostConfig) -> Self {
        let blocks = Arc::new(blocks(&cfg.dir));
        let host = LocalHost::open(cfg).unwrap();
        let (source, wanted) = RemoteChunkSource::pair();
        let session =
            NetSession::connect_local(host.owner_config(), blocks.clone(), source, wanted);
        let mut yard = Self {
            host,
            session,
            blocks,
            seen: BTreeMap::new(),
            at: BlockPos::new(0, 0, 0),
            waiting: BTreeSet::new(),
            upsets: Vec::new(),
            connected: false,
        };
        let mut feet = None;
        yard.until("出生", |_, e| {
            if let SessionEvent::Spawn { feet: at } = e {
                feet = Some(*at);
            }
            feet.is_some()
        });
        let feet = feet.unwrap();
        yard.session.set_pose(Some(PlayerPose {
            feet,
            ..Default::default()
        }));
        let [x, y, z] = feet.map(|v| v.floor() as i32);
        yard.at = BlockPos::new(x + 1, y + 1, z);
        yard.session.set_loaded_chunks(vec![yard.at.chunk()]);
        yard
    }

    /// 收事件直到 `done`；超时即失败。
    pub fn until(&mut self, what: &str, mut done: impl FnMut(&Self, &SessionEvent) -> bool) {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(20) {
            for event in self.pump() {
                if done(self, &event) {
                    return;
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!(
            "没等到{what}：{:?} 处看到 {:?}，问题 {:?}",
            self.at,
            self.block(),
            self.host.take_problems()
        );
    }

    /// 收一次事件，记下连接状态、回执和看到的方块。
    pub fn pump(&mut self) -> Vec<SessionEvent> {
        let events = self.session.poll_events();
        for event in &events {
            match event {
                SessionEvent::StateChanged(SessionState::Connected { .. }) if !self.connected => {
                    self.connected = true;
                }
                // 延迟更新也会再报一次已连接，不算。
                SessionEvent::StateChanged(SessionState::Connected { .. }) => {}
                SessionEvent::StateChanged(s) if self.connected => self.upsets.push(s.clone()),
                SessionEvent::CommandAck { prediction, .. }
                | SessionEvent::CommandErr { prediction, .. } => {
                    self.waiting.remove(prediction);
                }
                SessionEvent::ChunkUpdated { pos, chunk, .. } if *pos == self.at.chunk() => {
                    let BlockId(id) = chunk.get(self.at.local());
                    let name = mw_world::BlockRegistry::def(&*self.blocks, BlockId(id))
                        .map_or("base:air", |d| d.name.as_str());
                    self.seen.insert(self.at, name.to_owned());
                }
                _ => {}
            }
        }
        events
    }

    pub fn block(&self) -> &str {
        self.seen.get(&self.at).map_or("", String::as_str)
    }

    pub fn put(&self, name: &str) {
        let BlockPos { x, y, z } = self.at;
        self.session
            .send_server_command(format!("/setblock {x} {y} {z} {name}"));
    }

    pub fn dig(&mut self) {
        let BlockPos { x, y, z } = self.at;
        let sent = self.session.send(SessionCmd::BreakBlock { pos: [x, y, z] });
        self.waiting.insert(sent.unwrap());
    }

    /// 还没有回音的挖掘。
    pub fn unanswered(&self) -> usize {
        self.waiting.len()
    }

    pub fn see(&mut self, name: &str) {
        if self.block() != name {
            self.until(name, |y, _| y.block() == name);
        }
    }

    pub fn close(self) -> Vec<Problem> {
        self.host.close(Some(self.session), None)
    }
}

/// 盘上的一个状态域。
#[allow(dead_code)] // 各测试目标只用到一部分。
pub fn state(dir: &Path, domain: &str) -> Option<Vec<u8>> {
    let mut store = mw_save::DirStore::open_readonly(dir, &blocks(dir)).unwrap();
    store.read_state(domain).unwrap()
}
