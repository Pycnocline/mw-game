//! 弱网实测的场地：生成地形的账号服、代理和进服的客户端。
use mw_net::{Kind, Mode, NetSession, RemoteChunkSource, RemoteConfig, Request, Trust};
use mw_network::authority::{
    accounts_api::{FileAccounts, Policy},
    AuthorityConfig, AuthorityGrants, AuthorityService,
};
use mw_network::{identity::Identity, netsim, Server};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_world::{BlockPos, BlockRegistry, ChunkPos, Registry};
use mw_worldgen::{Palette, WorldGen};
use std::{collections::BTreeSet, num::NonZeroU32, path::Path, sync::Arc, time::Duration};

const SEED: i64 = 123;

pub fn env<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn world(dir: &Path) -> (Arc<Registry>, i32) {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    let generator = WorldGen::standard(SEED, palette);
    let height = (-64..192)
        .rev()
        .find(|&y| {
            let at = BlockPos::new(0, y, 0);
            let id = generator.chunk(at.chunk()).get(at.local());
            reg.is_solid(id) && !reg.is_liquid(id)
        })
        .unwrap();
    let meta = WorldMeta {
        seed: SEED,
        spawn: Some([0, i64::from(height), 0]),
        ..Default::default()
    };
    DirStore::create_generational(dir, &reg, meta)
        .unwrap()
        .flush()
        .unwrap();
    (Arc::new(reg), height)
}

pub fn percentile(mut v: Vec<u128>) -> String {
    if v.is_empty() {
        return "没有样本".into();
    }
    v.sort_unstable();
    format!(
        "中位 {} ms，最差 {} ms（{} 次）",
        v[v.len() / 2],
        v[v.len() - 1],
        v.len()
    )
}

pub struct Player {
    pub session: NetSession,
    pub source: Arc<RemoteChunkSource>,
}

pub fn join(addr: std::net::SocketAddr, pin: &str, name: &str, reg: Arc<Registry>) -> Player {
    join_with(addr, pin, name, reg, Mode::Quic)
}

pub fn join_with(
    addr: std::net::SocketAddr,
    pin: &str,
    name: &str,
    reg: Arc<Registry>,
    mode: Mode,
) -> Player {
    let request = Request {
        kind: Kind::Register,
        name,
        password: "secret-1",
        invite: "",
    };
    let ticket = mw_net::sign_in(addr, mode, pin, &request).expect("register");
    let (source, requests) = RemoteChunkSource::pair();
    let cfg = RemoteConfig {
        addr,
        trust: Trust::Pinned(pin.to_owned()),
        ticket,
        mode,
        expected_packs: mw_net::PackRequirements::empty(mw_net::ENGINE_VERSION),
        appearance_pack: None,
    };
    let session = NetSession::connect_with_source(cfg, reg, source.clone(), requests);
    Player { session, source }
}

/// 账号开服的服务端，前面挡着弱网代理。丢弃即停服并删掉世界。
pub struct Yard {
    pub reg: Arc<Registry>,
    pub proxy: netsim::Proxy,
    pub pin: String,
    _rt: tokio::runtime::Runtime,
    _tmp: tempfile::TempDir,
}

impl Yard {
    pub fn open(line: netsim::Line) -> Self {
        Self::open_with(line, false)
    }

    /// `tcp` 为真时代理走 TCP，客户端要用 [`Mode::Tcp`] 进服。
    pub fn open_with(line: netsim::Line, tcp: bool) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let (save, home) = (tmp.path().join("world"), tmp.path().join("server"));
        std::fs::create_dir_all(&home).unwrap();
        let (reg, height) = world(&save);

        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let policy = Policy {
            iterations: NonZeroU32::new(1000).unwrap(),
            ..Policy::default()
        };
        let accounts = FileAccounts::open(home.join("accounts"), policy).unwrap();
        let mut grants = AuthorityGrants::new();
        let spawn: BTreeSet<ChunkPos> = [0, 2]
            .map(|dy| BlockPos::new(0, height + dy, 0).chunk())
            .into();
        grants
            .open_to(Arc::new(accounts), spawn, Vec::<String>::new())
            .unwrap();
        let auth = AuthorityService::open(AuthorityConfig::new(&save, grants)).unwrap();
        let id = Identity::load_or_create(&home.join("id")).unwrap();
        let proxy = rt.block_on(async {
            let server = Server::bind("127.0.0.1:0".parse().unwrap(), Mode::Auto, &id)
                .await
                .unwrap()
                .with_authority(auth.clone());
            let addr = server.local_addr();
            tokio::spawn(server.run());
            auth.spawn_ticker(Duration::from_millis(50));
            if tcp {
                netsim::tcp(addr, line).await.unwrap()
            } else {
                netsim::udp(addr, line).await.unwrap()
            }
        });
        let pin = id.fingerprint();
        Self {
            reg,
            proxy,
            pin,
            _rt: rt,
            _tmp: tmp,
        }
    }
}
