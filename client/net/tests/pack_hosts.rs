//! 固定输入经过单机建档和真实服务端两次启动，独立断言每次装配的依赖顺序。
use mw_network::{
    authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, LiveClient},
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_play::{PackConfig, VoxelGame};
use mw_save::ChunkStore;
use mw_session::{OpId, PlayerId};
use mw_world::{Chunk, ChunkPos};

#[test]
fn both_hosts_open_identical_order_and_the_client_reads_the_scene() {
    let home = tempfile::tempdir().unwrap();
    let key = [17; 32];
    let pos = ChunkPos::new(0, 0, 0);
    let mut grants = AuthorityGrants::new();
    grants
        .grant(hash_ticket(&key), PlayerId(7), 1, pos)
        .unwrap();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let identity = Identity::load_or_create(&home.path().join("cert")).unwrap();
    for (index, expected) in [
        vec![],
        vec!["farm", "husbandry"],
        vec![
            "blocks",
            "combat",
            "economy",
            "endgame",
            "fluidfield",
            "logistics",
            "machine",
            "magic",
            "power",
            "structure",
            "vault",
        ],
    ]
    .into_iter()
    .enumerate()
    {
        let config =
            PackConfig::from_flags(index == 2, index == 2, index == 1, index == 1, index == 2);
        let dir = home.path().join(format!("world-{index}"));
        let mut local = VoxelGame::open_with_packs(
            &Default::default(),
            Some(dir.clone()),
            7,
            Default::default(),
            Default::default(),
            config,
        )
        .unwrap();
        local
            .with_save_store(|store| {
                store.put(pos, &Chunk::default());
                store.flush().unwrap();
            })
            .unwrap();
        assert_eq!(
            local
                .pack_plan()
                .ordered
                .iter()
                .map(|p| p.id)
                .collect::<Vec<_>>(),
            expected
        );
        let requirements = local.pack_requirements().clone();
        let plan = local.pack_plan().clone();
        let blocks = local.registry_arc();
        drop(local);
        let mut cfg = AuthorityConfig::from_saved(&dir, grants.clone());
        cfg.packs.reverse();
        let host = AuthorityService::open(cfg.clone()).unwrap();
        assert_eq!(host.requirements(), &requirements);
        let config = mw_play::pack_config_from_requirements(host.requirements()).unwrap();
        assert_eq!(mw_play::resolve_pack_plan(&config).unwrap(), plan);
        assert!(host.dormant_packs().is_empty());
        let server = runtime
            .block_on(Server::bind(
                "127.0.0.1:0".parse().unwrap(),
                Mode::Tcp,
                &identity,
            ))
            .unwrap()
            .with_authority(host.clone());
        let client = LiveClient::new(
            server.local_addr(),
            Trust::Pinned(identity.fingerprint()),
            key,
        );
        let stop = server.shutdown_handle();
        let task = runtime.spawn(server.run());
        let (_, advertised) = runtime
            .block_on(client.fetch_requirements(Mode::Tcp, Some("local-look")))
            .unwrap();
        assert_eq!(advertised, requirements);
        let (_, reply) = runtime
            .block_on(client.handshake_packs(Mode::Tcp, &requirements, Some("local-look")))
            .unwrap();
        assert_eq!(
            reply.verify_for_entry(&requirements).unwrap(),
            &requirements
        );
        runtime
            .block_on(client.fetch_scene(Mode::Tcp, OpId(100), pos, None, &*blocks, None))
            .unwrap();
        stop.trigger();
        runtime.block_on(task).unwrap().unwrap();
        host.tick().unwrap();
        host.save_at_boundary(&dir).unwrap();
        drop(host);
        let again = AuthorityService::open(cfg).unwrap();
        assert_eq!(again.requirements(), &requirements);
        drop(again);
        let solo = VoxelGame::open(Some(dir), 999, Default::default()).unwrap();
        assert_eq!(solo.pack_plan(), &plan);
    }
}
