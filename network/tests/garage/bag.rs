//! 数背包里的东西。
use super::Me;
use anyhow::{anyhow, Result};
use mw_items::{Catalog, ItemRegistry};
use mw_network::Mode;
use mw_runtime::PackPlan;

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
