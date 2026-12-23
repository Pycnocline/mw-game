//! 联机给抽屉柜装加深件：装上一个扣一件，最多三个。

use anyhow::{anyhow, Context, Result};
use mw_items::{Catalog, ItemRegistry};
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        CommandPerm, LiveClient, LOOK_NONE,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_runtime::{resolve_packs, ENGINE_VERSION};
use mw_session::{OpId, PlayerId};

#[allow(dead_code)]
mod support;
use support::chests::make_save;
use support::{give, POS};

const TICKET: [u8; 32] = [53; 32];
/// 放抽屉的空位。
const AT: [i32; 3] = [1, 1, 0];

/// 和开服时一样的物品表：基础物品、全部内置包，再接各包的后置物品。
fn items() -> Result<ItemRegistry> {
    let plan = resolve_packs(ENGINE_VERSION, &mw_packs::builtin().manifests())
        .map_err(|e| anyhow!("{e:?}"))?;
    let base = || -> Result<Catalog> {
        let mut catalog = Catalog::default();
        mw_sandbox::append_items(&mut catalog).map_err(|e| anyhow!("{e:?}"))?;
        mw_packs::builtin()
            .append_items(&plan, &mut catalog)
            .map_err(|e| anyhow!("{e:?}"))?;
        Ok(catalog)
    };
    let known = base()?.build().map_err(|e| anyhow!("{e:?}"))?.0;
    let mut catalog = base()?;
    mw_packs::builtin()
        .append_late_items(&plan, &mut catalog, &known)
        .map_err(|e| anyhow!("{e:?}"))?;
    mw_voyage::blocks::append_items(&mut catalog).map_err(|e| anyhow!("{e:?}"))?;
    Ok(catalog.build().map_err(|e| anyhow!("{e:?}"))?.0)
}

#[tokio::test]
async fn a_drawer_takes_three_depth_kits_and_no_more() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir, None)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, POS)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
    // 抽屉和加深件的物品由玩法包登记，开服启用全部内置包。
    let mut config = AuthorityConfig::new(&dir, grants);
    config.packs = mw_packs::builtin().manifests();
    let auth = AuthorityService::open(config)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let c = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    tokio::spawn(server.run());

    give(&c, 1, "drawer_convert", 1).await.context("drawer")?;
    let place = AuthorityCommand::PlaceBlock {
        pos: AT,
        block: "base:drawer_convert".into(),
    };
    c.submit_command(Mode::Tcp, OpId(2), &place)
        .await
        .context("place")?;
    // 抽屉放下去后快捷栏第一格空出来，加深件正好进这一格。
    give(&c, 3, "drawer_depth_kit", 4).await.context("kits")?;
    let fit = AuthorityCommand::Use {
        pos: AT,
        face: 2,
        hand: 0,
        look: LOOK_NONE,
        expect_chunk_rev: 0,
    };
    for op in 4..7 {
        c.submit_command(Mode::Tcp, OpId(op), &fit)
            .await
            .with_context(|| format!("kit {op}"))?;
    }
    // 第四个装不上，手里那件还在。
    assert!(c.submit_command(Mode::Tcp, OpId(7), &fit).await.is_err());
    let (_, snap) = c.fetch_inventory(Mode::Tcp).await?;
    let items = items()?;
    let inv = mw_player_store::decode_inv(&items, &snap.data)?;
    let kit = items.id("drawer_depth_kit").context("kit item")?;
    assert_eq!(inv.inv.count(kit), 1);
    Ok(())
}
