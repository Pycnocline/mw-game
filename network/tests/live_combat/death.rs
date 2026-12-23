//! 联机死亡原因同步：击杀出现在 `fetch_deaths`，普通离开/卸载不出现。

use super::{mob_next_to_player, rig, struck_state};
use anyhow::Result;
use mw_network::Mode;

#[tokio::test]
async fn killing_a_mob_reports_it_in_fetch_deaths() -> Result<()> {
    let r = rig(Some(struck_state()), true).await?;
    let id = mob_next_to_player(&r).await?;
    assert!(r.client.fetch_deaths(Mode::Tcp).await?.is_empty());

    r.give("iron_sword", 1).await?;
    r.select(0).await?;
    let mut swings = 0;
    while r.mobs().await?.iter().any(|m| m.id == id) {
        r.attack(id).await?;
        swings += 1;
        assert!(swings < 30);
        r.tick(2)?;
    }
    let deaths = r.client.fetch_deaths(Mode::Tcp).await?;
    assert!(
        deaths.iter().any(|&(_, dead_id)| dead_id == id),
        "击杀后应出现在 MWE1/D 列表: {deaths:?}"
    );
    Ok(())
}
