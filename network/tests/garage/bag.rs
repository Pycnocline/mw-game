//! 数背包里的东西。
use super::Me;
use anyhow::{anyhow, Context, Result};
use mw_items::{Catalog, ItemRegistry};
use mw_network::{authority::AuthorityCommand, sync::SceneDrop, Mode};
use mw_runtime::PackPlan;
use mw_session::OpId;
use mw_world::Registry;

/// 服务端按这些玩法包装出来的物品表。
fn items() -> Result<ItemRegistry> {
    let ordered = super::packs();
    let (plan, packs) = (PackPlan { ordered }, mw_packs::builtin());
    let base = || {
        let mut catalog = Catalog::default();
        mw_sandbox::append_items(&mut catalog).map_err(|e| anyhow!("{e:?}"))?;
        let done = packs.append_items(&plan, &mut catalog);
        done.map_err(|e| anyhow!("{e:?}"))?;
        anyhow::Ok(catalog)
    };
    let known = base()?.build().map_err(|e| anyhow!("{e:?}"))?.0;
    let mut catalog = base()?;
    let late = packs.append_late_items(&plan, &mut catalog, &known);
    late.map_err(|e| anyhow!("{e:?}"))?;
    Ok(catalog.build().map_err(|e| anyhow!("{e:?}"))?.0)
}

/// 背包里还有几件这种东西。
pub async fn held(me: &Me, item: &str) -> Result<u32> {
    let (_, snap) = me.up.client.fetch_inventory(Mode::Tcp).await?;
    let items = items()?;
    let id = items.id(item).ok_or_else(|| anyhow!("item {item}"))?;
    let inv = mw_player_store::decode_inv(&items, &snap.data)?;
    let mine = inv.inv.slots().iter().flatten().filter(|s| s.item == id);
    Ok(mine.map(|s| s.count).sum())
}

/// 这种东西在背包的第几格。
pub async fn slot_of(me: &Me, item: &str) -> Result<u8> {
    let (_, snap) = me.up.client.fetch_inventory(Mode::Tcp).await?;
    let items = items()?;
    let id = items.id(item).ok_or_else(|| anyhow!("item {item}"))?;
    let inv = mw_player_store::decode_inv(&items, &snap.data)?;
    let mut all = inv.inv.slots().iter();
    let at = all.position(|s| s.is_some_and(|s| s.item == id));
    Ok(at.ok_or_else(|| anyhow!("no {item}"))? as u8)
}

/// 附近掉着的东西，车里车外都算。
pub async fn loose(me: &mut Me, blocks: &Registry) -> Result<Vec<SceneDrop>> {
    let mut found = std::collections::BTreeMap::new();
    for pos in super::chunks() {
        me.op += 1;
        let (c, op) = (&me.up.client, OpId(me.op));
        let (_, _, view) = c
            .fetch_scene(Mode::Tcp, op, pos, None, blocks, None)
            .await?;
        found.extend(view.drops().map(|d| (d.id, d.clone())));
    }
    Ok(found.into_values().collect())
}

/// 等挖下来的东西能捡了，把附近掉着的全捡进背包，返回捡了几堆。
pub async fn gather(me: &mut Me, blocks: &Registry) -> Result<usize> {
    me.ticks(12)?;
    let found = loose(me, blocks).await?;
    for drop_id in found.iter().map(|d| d.id) {
        me.op += 1;
        let take = AuthorityCommand::Pickup {
            drop_id,
            expect_drop_rev: 0,
        };
        let op = OpId(me.op);
        let done = me.up.client.submit_command(Mode::Tcp, op, &take).await;
        done.with_context(|| format!("捡不起 {drop_id}"))?;
    }
    Ok(found.len())
}
