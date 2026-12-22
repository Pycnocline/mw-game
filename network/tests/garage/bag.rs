//! 数背包里的东西。
use super::Me;
use anyhow::{anyhow, Result};
use mw_network::Mode;

/// 背包里还有几件这种东西。
pub async fn held(me: &Me, item: &str) -> Result<u32> {
    let (_, snap) = me.up.client.fetch_inventory(Mode::Tcp).await?;
    let mut catalog = mw_items::Catalog::default();
    mw_sandbox::append_items(&mut catalog).map_err(|e| anyhow!("{e:?}"))?;
    mw_packs::vehicle::append_items(&mut catalog).map_err(|e| anyhow!("{e:?}"))?;
    let items = catalog.build().map_err(|e| anyhow!("{e:?}"))?.0;
    let id = items.id(item).ok_or_else(|| anyhow!("item {item}"))?;
    let inv = mw_player_store::decode_inv(&items, &snap.data)?;
    let mine = inv.inv.slots().iter().flatten().filter(|s| s.item == id);
    Ok(mine.map(|s| s.count).sum())
}
