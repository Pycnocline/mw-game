//! 进程内的服务加一个客户端，按桌面端每帧的收发方式驱动；给两种宿主的对比用。
use glam::Vec3;
use mw_net::{LocalConfig, NetSession, PlayerPose, RemoteChunkSource, SessionCmd, SessionEvent};
use mw_network::authority::{
    accounts_api::{Accounts, AuthError, Request, Session},
    hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, LiveClient,
};
use mw_play::{PackConfig, VoxelGame};
use mw_runtime::ThreadMode;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::BlockPos;
use std::{
    collections::BTreeMap,
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

const TICKET: [u8; 32] = [7; 32];

/// 只有房主一个账号，凭证就是本进程里的票据。
struct Owner;

impl Accounts for Owner {
    fn authenticate(&self, _: &Request<'_>, _: Duration) -> Result<Session, AuthError> {
        Err(AuthError::Full)
    }
    fn resolve(&self, token_sha256: &[u8; 32]) -> Option<u64> {
        (*token_sha256 == hash_ticket(&TICKET)).then_some(1)
    }
    fn is_member(&self, player: u64) -> bool {
        player == 1
    }
    fn members(&self) -> Vec<u64> {
        vec![1]
    }
    fn name_of(&self, player: u64) -> Option<String> {
        self.is_member(player).then(|| "me".to_owned())
    }
}

/// 进程内服务加会话。丢弃时停下推进线程。
pub struct Host {
    session: NetSession,
    stop: Arc<AtomicBool>,
    pub ticks: Arc<Mutex<Vec<f64>>>,
    pub sent: BTreeMap<u64, Instant>,
    pub acks: Vec<f64>,
    synced: Instant,
}

impl Host {
    pub fn open(dir: &Path, cfg: StreamConfig) -> (Self, VoxelGame) {
        let floor = mw_save::read_world_meta(dir).unwrap().spawn.unwrap();
        let [x, y, z] = floor.map(|v| v as i32);
        let near = [-1, 0, 2].map(|dy| BlockPos::new(x, y + dy, z).chunk());
        let mut grants = AuthorityGrants::new();
        grants
            .open_to(Arc::new(Owner), near.into(), ["me".to_owned()])
            .unwrap();
        let mut config = AuthorityConfig::from_saved(dir, grants);
        // 单机默认按核数开区块线程，服务端默认只开一个，要比就得一样。
        config.thread_mode = Some(ThreadMode::Auto);
        let auth = AuthorityService::open(config).unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let ticks: Arc<Mutex<Vec<f64>>> = Arc::default();
        let (halt, log, clock) = (stop.clone(), Arc::clone(&ticks), auth.clone());
        std::thread::spawn(move || {
            let mut next = Instant::now();
            while !halt.load(Ordering::Relaxed) {
                let since = Instant::now();
                clock.tick().unwrap();
                let ms = since.elapsed().as_secs_f64() * 1e3;
                log.lock().unwrap().push(ms);
                next = (next + Duration::from_millis(50)).max(Instant::now());
                std::thread::sleep(next - Instant::now());
            }
        });
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let asks = LiveClient::local(auth.clone(), TICKET);
        let (_, packs) = rt
            .block_on(asks.fetch_requirements(mw_net::Mode::Auto, None))
            .unwrap();
        let (source, wanted) = RemoteChunkSource::pair();
        let game = VoxelGame::open_remote(
            &Models::default(),
            source.clone(),
            Vec3::ZERO,
            cfg,
            PackConfig::default(),
        )
        .unwrap();
        let config = LocalConfig {
            service: auth,
            ticket: TICKET,
            expected_packs: packs,
        };
        let session = NetSession::connect_local(config, game.registry_arc(), source, wanted);
        let host = Self {
            session,
            stop,
            ticks,
            sent: BTreeMap::new(),
            acks: Vec::new(),
            synced: Instant::now(),
        };
        (host, game)
    }

    /// 和桌面端每帧收发的那一段一样，算进这一帧的耗时里。
    pub fn before(&mut self, game: &mut VoxelGame) {
        for event in self.session.poll_events() {
            match event {
                SessionEvent::Spawn { feet } => game.apply_remote_spawn(feet),
                SessionEvent::ChunkUpdated { pos, chunk, .. } => {
                    game.apply_remote_chunk(pos, chunk)
                }
                SessionEvent::ChunkRevoked { pos } => game.revoke_remote_scene(pos),
                SessionEvent::Presence {
                    correction: Some(c),
                    ..
                } => {
                    let feet = game.replay_walk(c.pose.feet, &c.after);
                    self.session.retrace(&feet);
                }
                SessionEvent::CommandAck { prediction, .. } => {
                    if let Some(at) = self.sent.remove(&prediction.0.get()) {
                        self.acks.push(at.elapsed().as_secs_f64() * 1e3);
                    }
                }
                SessionEvent::CommandErr {
                    prediction, error, ..
                } => {
                    self.sent.remove(&prediction.0.get());
                    println!("  操作失败：{error}");
                }
                SessionEvent::StateChanged(state) => println!("  连接：{state:?}"),
                _ => {}
            }
        }
    }

    pub fn after(&mut self, game: &VoxelGame) {
        let player = game.player();
        self.session
            .set_pose(game.remote_ready().then(|| PlayerPose {
                feet: player.body.pos.as_vec3().to_array(),
                yaw: player.look.yaw.rem_euclid(std::f32::consts::TAU),
                crouching: player.body.crouching,
                ..Default::default()
            }));
        if self.synced.elapsed() >= Duration::from_millis(250) {
            self.synced = Instant::now();
            self.session.set_loaded_chunks(game.loaded_chunks());
        }
    }

    pub fn dig(&mut self, game: &VoxelGame, nth: i32) {
        let p = game.player().body.pos;
        let [x, y, z] = [p.x, p.y - 0.5, p.z].map(|v| v.floor() as i32);
        let pos = [x + nth % 3 - 1, y, z + nth / 3 % 3 - 1];
        if let Some(id) = self.session.send(SessionCmd::BreakBlock { pos }) {
            self.sent.insert(id.0.get(), Instant::now());
        }
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
