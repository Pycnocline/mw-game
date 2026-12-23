//! 真实服务端加真实联机客户端的台架：本机只喂输入，命令经会话发出，世界与背包以服务端为准。

use super::super::session_cmd;
use glam::Vec3;
use mw_net::{
    Mode, NetSession, PlayerId, PlayerPose, PredictionId, RemoteChunkSource, RemoteConfig,
    SessionEvent, Trust,
};
use mw_network::authority::{
    hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm,
};
use mw_network::identity::Identity;
use mw_network::Server;
use mw_play::{Mode as PlayMode, PackConfig, RemoteCmd, Survival, VoxelGame};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};

mod aim;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub use mw_player::FrameInput;

const TICKET: [u8; 32] = [63; 32];
const DT: f32 = 1.0 / 60.0;

pub struct Rig {
    _home: tempfile::TempDir,
    _rt: tokio::runtime::Runtime,
    auth: Arc<AuthorityService>,
    session: NetSession,
    game: VoxelGame,
    items: Arc<mw_items::ItemRegistry>,
    inv: mw_items::PlayerInv,
    /// 上一帧的眼位，瞄准时用。
    eye: Vec3,
    pending: BTreeSet<PredictionId>,
    /// 被服务端拒绝的命令说明。
    pub refused: Vec<String>,
}

/// 一块 16×16 的泥土地加一格水。服务端把玩家放在原点那一列的地面上，田都在够得着的范围内。
fn create_save(dir: &std::path::Path, registry: &Registry) {
    let id = |name: &str| registry.lookup(name).expect(name);
    let mut chunk = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            chunk.set(LocalPos::new(x, 0, z), id("base:dirt"));
        }
    }
    chunk.set(LocalPos::new(4, 0, 3), id("base:water"));
    let mut store = DirStore::create(dir, registry, WorldMeta::default()).expect("建档");
    store.put(ChunkPos::new(0, 0, 0), &chunk);
    store.flush().expect("落盘");
}

impl Rig {
    pub fn open() -> Self {
        let home = tempfile::tempdir().unwrap();
        let save = home.path().join("save");
        let (source, requests) = RemoteChunkSource::pair();
        let game = VoxelGame::open_remote(
            &crate::voxel_pack::models().0,
            source.clone(),
            Vec3::new(0.5, 4.0, 0.5),
            mw_stream::StreamConfig::default(),
            PackConfig::default(),
        )
        .expect("客户端开局");
        create_save(&save, game.registry());
        let mut grants = AuthorityGrants::new();
        grants
            .grant(hash_ticket(&TICKET), PlayerId(3), 1, ChunkPos::new(0, 0, 0))
            .unwrap();
        grants.grant_commands(PlayerId(3), [CommandPerm::Give]);
        let mut cfg = AuthorityConfig::new(&save, grants);
        cfg.tick_ms = 1000;
        cfg.packs = vec![mw_play::FARM_MANIFEST];
        let auth = AuthorityService::open(cfg).expect("开服");
        let identity = Identity::load_or_create(&home.path().join("id")).unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let server = rt
            .block_on(Server::bind(
                "127.0.0.1:0".parse().unwrap(),
                Mode::Tcp,
                &identity,
            ))
            .expect("监听")
            .with_authority(auth.clone());
        let addr = server.local_addr();
        rt.spawn(server.run());
        let config = RemoteConfig {
            addr,
            trust: Trust::Pinned(identity.fingerprint()),
            ticket: TICKET,
            mode: Mode::Tcp,
            expected_packs: auth.requirements().clone(),
            appearance_pack: None,
        };
        let session =
            NetSession::connect_with_source(config, game.registry_arc(), source, requests);
        session.set_loaded_chunks(vec![ChunkPos::new(0, 0, 0)]);
        let items = game.shared_catalog().0;
        let mut rig = Self {
            _home: home,
            _rt: rt,
            auth,
            session,
            game,
            items,
            inv: mw_items::PlayerInv::new(),
            eye: Vec3::ZERO,
            pending: BTreeSet::new(),
            refused: Vec::new(),
        };
        rig.wait("进服并收到区块", |r| {
            r.frame(FrameInput::default());
            r.game.remote_ready() && r.block([1, 0, 1]) == "base:dirt"
        });
        rig
    }

    fn wait(&mut self, what: &str, mut done: impl FnMut(&mut Self) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(20);
        while !done(self) {
            assert!(
                Instant::now() < deadline,
                "等待超时：{what}；被拒：{:?}",
                self.refused
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn receive(&mut self) {
        for event in self.session.poll_events() {
            match event {
                SessionEvent::Spawn { feet } => self.game.apply_remote_spawn(feet),
                SessionEvent::ChunkUpdated { pos, chunk, .. } => {
                    self.game.apply_remote_chunk(pos, chunk)
                }
                SessionEvent::Inventory { data, .. } => {
                    self.inv = mw_play::decode_server_inventory(&self.items, &data).unwrap();
                    self.game.adopt_server_selection(self.inv.selected);
                }
                SessionEvent::CommandAck { prediction, .. } => {
                    self.pending.remove(&prediction);
                }
                SessionEvent::CommandErr {
                    prediction, error, ..
                } => {
                    self.pending.remove(&prediction);
                    self.refused.push(error);
                }
                _ => {}
            }
        }
    }

    /// 跑一帧：收事件、喂输入、上报位姿、把本帧的命令按桌面端的映射发出去。
    pub fn frame(&mut self, input: FrameInput) {
        self.receive();
        let mut survival = Survival {
            inv: &mut self.inv,
            items: &self.items,
            mode: PlayMode::Survival,
        };
        let out = self.game.frame_with(&input, DT, &mut survival);
        self.eye = out.camera.eye.as_vec3();
        if !self.game.remote_ready() {
            return;
        }
        let player = self.game.player();
        self.session.set_pose(Some(PlayerPose {
            feet: player.body.pos.as_vec3().to_array(),
            yaw: player.look.yaw.rem_euclid(std::f32::consts::TAU),
            pitch: player.look.pitch,
            aboard: None,
            lift: None,
            crouching: player.body.crouching,
        }));
        let mut cmds: Vec<RemoteCmd> = self.game.remote_select_cmd().into_iter().collect();
        cmds.extend(self.game.remote_use_cmds());
        for cmd in cmds {
            let cmd = session_cmd(cmd);
            self.pending
                .insert(self.session.send(cmd).expect("发送命令"));
        }
    }

    /// 等在途命令都有回执，再收一小会儿随后的区块与背包。
    pub fn settle(&mut self) {
        self.wait("命令回执", |r| {
            r.receive();
            r.pending.is_empty()
        });
        for _ in 0..30 {
            self.receive();
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    pub fn block(&self, at: [i32; 3]) -> String {
        self.game
            .block(BlockPos::new(at[0], at[1], at[2]))
            .and_then(|id| self.game.registry().def(id))
            .map_or_else(String::new, |def| def.name.to_string())
    }

    pub fn count(&self, key: &str) -> u32 {
        let item = self.items.id(key).expect(key);
        self.inv
            .inv
            .slots()
            .iter()
            .chain(self.inv.pack.slots())
            .flatten()
            .filter(|s| s.item == item)
            .map(|s| s.count)
            .sum()
    }

    pub fn give(&mut self, key: &str, count: u32) {
        let before = self.count(key);
        self.session
            .send_server_command(format!("/give {key} {count}"));
        self.wait("发放物品", |r| {
            r.receive();
            r.count(key) == before + count
        });
    }

    /// 按数字键换到拿着 `key` 的快捷栏格。
    pub fn hold(&mut self, key: &str) {
        let item = self.items.id(key).expect(key);
        let slot = (0..9)
            .find(|&i| self.inv.inv.get(i).is_some_and(|s| s.item == item))
            .expect("快捷栏里有这件物品");
        self.frame(FrameInput {
            slot_key: Some(slot),
            ..Default::default()
        });
        self.settle();
    }

    /// 右键按一下：按下、松开各一帧。
    pub fn click(&mut self, sneak: bool) {
        self.press(sneak, true);
        self.release();
        self.settle();
    }

    /// 右键的一帧：`first` 是刚按下，否则是按住。
    pub fn press(&mut self, sneak: bool, first: bool) {
        let mut input = FrameInput {
            use_pressed: first,
            use_held: true,
            ..Default::default()
        };
        input.movement.sneak = sneak;
        self.frame(input);
    }

    pub fn release(&mut self) {
        self.frame(FrameInput::default());
    }

    pub fn grow(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.auth.tick().expect("推进");
        }
    }
}
