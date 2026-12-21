//! 真实连接下由权威背包判定确认、幂等重试和恢复。
use anyhow::Result;
use mw_actions::{
    base::disposal::{confirm_bin, confirm_sink, RECOVER_BIN, RECOVER_SINK},
    ContainerOp,
};
use mw_items::{ItemStack, PlayerInv};
use mw_mod_containers::disposal::{DisposalSummary, BIN_BLOCK, SINK_BLOCK};
use mw_network::{
    authority::{AuthorityCommand, AuthorityConfig, AuthorityService, LiveClient},
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::OpId;
use mw_world::{BlockDef, Chunk, LocalPos, Registry};

#[allow(dead_code)]
mod support;
use support::{give, make_grants, stored_count, POS, TICKET};

#[tokio::test]
async fn disposal_survives_retries_over_tcp_and_quic() -> Result<()> {
    for (name, item, undo) in [
        (BIN_BLOCK, "dirt", RECOVER_BIN),
        (SINK_BLOCK, "bucket_water", RECOVER_SINK),
    ] {
        let home = tempfile::tempdir()?;
        let dir = home.path().join("save");
        let mut blocks = Registry::new();
        let id = blocks.register(BlockDef::solid(name, 1)).unwrap();
        let mut chunk = Chunk::default();
        chunk.set(LocalPos::new(3, 1, 0), id);
        let pos = [3, 1, 0];
        {
            let meta = WorldMeta {
                spawn: Some([0, 0, 0]),
                ..Default::default()
            };
            let mut store = DirStore::create_generational(&dir, &blocks, meta)?;
            store.begin_batch();
            store.put(POS, &chunk);
            store.flush()?;
        }
        let identity = Identity::load_or_create(&home.path().join("id"))?;
        let auth = AuthorityService::open(AuthorityConfig::new(&dir, make_grants()?))?;
        let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &identity)
            .await?
            .with_authority(auth.clone());
        let c = LiveClient::new(
            server.local_addr(),
            Trust::Pinned(identity.fingerprint()),
            TICKET,
        );
        tokio::spawn(server.run());
        give(&c, 1, item, 1).await?;
        let items = support::chests::items();
        let mut inv = PlayerInv::new();
        inv.inv
            .set(0, Some(ItemStack::new(items.id(item).unwrap(), 1)));
        let op = if name == BIN_BLOCK {
            confirm_bin(&items, &inv)
        } else {
            confirm_sink(&items, &inv)
        }
        .unwrap();
        let cmd = |ContainerOp { kind, slot, count }| AuthorityCommand::Container {
            pos,
            kind,
            slot,
            count,
            expect_rev: 0,
        };
        for mode in [Mode::Tcp, Mode::Quic] {
            c.submit_command(mode, OpId(1), &cmd(op)).await?;
        }
        let data = c.fetch_container(Mode::Tcp, pos).await?.1.data.unwrap();
        let summary = DisposalSummary::decode(&data).unwrap();
        assert_eq!(summary.stacks, 1);
        assert_eq!(
            summary.lost,
            if name == BIN_BLOCK { [0, 0] } else { [1000, 0] }
        );
        c.submit_command(Mode::Quic, OpId(2), &cmd(undo)).await?;
        assert!(c
            .submit_command(Mode::Tcp, OpId(3), &cmd(undo))
            .await
            .is_err());
        auth.save_at_boundary(&dir)?;
        assert_eq!(stored_count(&dir, &blocks, 7, item)?, 1);
        assert_eq!(stored_count(&dir, &blocks, 7, "bucket").unwrap_or(0), 0);
    }
    Ok(())
}
