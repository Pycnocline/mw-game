//! 联机谐导棒：拿棒头右键充谐台装到棒上，棒头少一个，棒带上状态。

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
use mw_sandbox::wand::{wand, Focus};
use mw_session::{OpId, PlayerId};

#[allow(dead_code)]
mod support;
use support::chests::make_save_placed;
use support::{give, POS};

const TICKET: [u8; 32] = [54; 32];
/// 放充谐台的空位。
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
async fn a_focus_is_fitted_to_the_wand_at_the_charger() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save_placed(&dir, None, &[], &[(AT, "base:essence_charger")])?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, POS)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
    let mut config = AuthorityConfig::new(&dir, grants);
    config.packs = mw_packs::builtin().manifests();
    let auth = AuthorityService::open(config)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let c = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    tokio::spawn(server.run());

    // 棒头进快捷栏第一格（手里那格），棒在后一格。
    give(&c, 1, "wand_focus_mend", 2).await.context("focus")?;
    give(&c, 2, "wand_t1", 1).await.context("wand")?;
    let fit = AuthorityCommand::Use {
        pos: AT,
        face: 2,
        hand: 0,
        look: LOOK_NONE,
        expect_chunk_rev: 0,
    };
    c.submit_command(Mode::Tcp, OpId(3), &fit)
        .await
        .context("fit")?;
    // 唯一的棒已经有棒头：再按一次什么都不动。
    c.submit_command(Mode::Tcp, OpId(4), &fit)
        .await
        .context("again")?;

    let (_, snap) = c.fetch_inventory(Mode::Tcp).await?;
    let items = items()?;
    let inv = mw_player_store::decode_inv(&items, &snap.data)?;
    let focus = items.id("wand_focus_mend").context("focus item")?;
    assert_eq!(inv.inv.count(focus), 1);
    let (tier, state) = inv
        .inv
        .slots()
        .iter()
        .flatten()
        .find_map(|s| wand(&items, *s))
        .context("wand")?;
    assert_eq!((tier, state.focus), (1, Some(Focus::Mend)));
    Ok(())
}
