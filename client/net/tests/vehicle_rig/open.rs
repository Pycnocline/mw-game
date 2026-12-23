//! 开服务端、写存档、让两个客户端进场；中间可以夹一条慢线路。
use super::{chunks, terrain, trunk_bytes, Client, Stage, FLOOR};
use glam::Vec3;
use mw_net::{Mode, PlayerId, RemoteChunkSource, RemoteConfig, Trust};
use mw_network::{
    authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm},
    identity::Identity,
    netsim, Server,
};
use mw_play::{PackConfig, VoxelGame};
use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta};
use mw_scene::voxel::models::Models;
use std::time::{Duration, Instant};

impl Stage {
    pub fn open(mode: Mode, line: Option<netsim::Line>) -> Self {
        let home = tempfile::tempdir().unwrap();
        let dir = home.path().join("live");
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

        let mut grants = AuthorityGrants::new();
        let keys = [[31; 32], [32; 32]];
        for (key, id) in keys.iter().zip(1..) {
            for c in chunks() {
                grants.grant(hash_ticket(key), PlayerId(id), 1, c).unwrap();
            }
        }
        for id in 1..=2 {
            grants.grant_commands(PlayerId(id), [CommandPerm::Give]);
        }
        let bus = AuthorityService::open(AuthorityConfig::new(&dir, grants)).unwrap();
        let id = Identity::load_or_create(&home.path().join("cert")).unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let server = rt
            .block_on(Server::bind("127.0.0.1:0".parse().unwrap(), mode, &id))
            .unwrap()
            .with_authority(bus.clone());
        let real = server.local_addr();
        rt.spawn(server.run());
        let proxy = line.map(|line| {
            rt.block_on(async {
                let tcp = mode == Mode::Tcp;
                let made = if tcp {
                    netsim::tcp(real, line).await
                } else {
                    netsim::udp(real, line).await
                };
                made.unwrap()
            })
        });
        let addr = proxy.as_ref().map_or(real, |p| p.addr);
        let all = keys.map(|ticket| {
            Client::join(RemoteConfig {
                expected_packs: mw_net::PackRequirements::empty(mw_net::ENGINE_VERSION),
                appearance_pack: None,
                addr,
                trust: Trust::Pinned(id.fingerprint()),
                ticket,
                mode,
            })
        });
        Self {
            bus,
            all,
            last: Instant::now(),
            due: Duration::ZERO,
            keep: Box::new((home, rt, proxy)),
        }
    }
}
