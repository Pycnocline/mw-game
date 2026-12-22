//! 联机换算抽屉：服务端按与单机相同的规则存取。铁锭与铁块共用一个总量（按铁锭计，上限 2304）。

use anyhow::{Context, Result};
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        CommandPerm, LiveClient,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_session::{OpId, PlayerId};

#[allow(dead_code)]
mod support;
use support::chests::{held, make_save, seeded, stored};
use support::{give, stored_count, POS};

const A: [u8; 32] = [43; 32];
/// 放抽屉的空位。
const AT: [i32; 3] = [1, 1, 0];

#[tokio::test]
async fn placed_conversion_drawer_trades_ingots_and_blocks() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir, Some(&seeded()))?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&A), PlayerId(7), 1, POS)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
    // 换算抽屉的物品由玩法包登记，开服启用全部内置包。
    let mut config = AuthorityConfig::new(&dir, grants);
    config.packs = mw_packs::builtin().manifests();
    let auth = AuthorityService::open(config)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let a = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), A);
    tokio::spawn(server.run());

    let mut op = 0;
    let mut next = || {
        op += 1;
        OpId(op)
    };
    give(&a, next().0, "drawer_convert", 1)
        .await
        .context("give drawer")?;
    a.submit_command(
        Mode::Tcp,
        next(),
        &AuthorityCommand::PlaceBlock {
            pos: AT,
            block: "base:drawer_convert".into(),
        },
    )
    .await
    .context("place")?;
    give(&a, next().0, "iron_block", 3)
        .await
        .context("give block")?;
    let container = |kind, slot, count| AuthorityCommand::Container {
        pos: AT,
        kind,
        slot,
        count,
        expect_rev: 0,
    };
    // 手持 3 块铁块放进小件格：按 27 个铁锭存。
    a.submit_command(Mode::Tcp, next(), &container(1, 0, 3))
        .await
        .context("put")?;
    let count = |item: &str| -> Result<u32> {
        auth.save_at_boundary(&dir)?;
        Ok(stored_count(&dir, &blocks, 7, item).unwrap_or(0))
    };
    let inside = |item: &str| -> Result<Option<u32>> {
        auth.save_at_boundary(&dir)?;
        Ok(held(&stored(&dir, &blocks)?, AT, item))
    };
    assert_eq!(inside("iron_ingot")?, Some(27));
    // 从大件格取 2 块，从小件格取 4 个锭：27 - 18 - 4 = 5。
    a.submit_command(Mode::Tcp, next(), &container(0, 1, 2))
        .await?;
    a.submit_command(Mode::Tcp, next(), &container(0, 0, 4))
        .await?;
    assert_eq!(inside("iron_ingot")?, Some(5));
    assert_eq!(count("base:iron_block")?, 2);
    assert_eq!(count("base:iron_ingot")?, 4);
    // 剩 5 个锭换不出整块。
    let none = a
        .submit_command(Mode::Tcp, next(), &container(0, 1, 1))
        .await;
    assert!(none.is_err(), "{none:?}");
    Ok(())
}
