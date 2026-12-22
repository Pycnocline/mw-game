//! 联机货运：按时钟把矿卸进起航台旁的箱子、从里面扣燃料，外域右键控制台重新清点钻机。

use anyhow::Result;
use mw_mod_containers::Containers;
use mw_network::Mode;
use mw_save::{DirStore, StateStore};
use mw_session::OpId;
use mw_voyage::station::Station;
use mw_world::Registry;
use std::sync::Arc;

#[allow(dead_code)]
mod voyage_support;
use voyage_support::*;

/// 读回存档里的箱子和远外域站点。
fn stored(r: &Rig) -> Result<(u32, u32, Station)> {
    let dir = r.home.path().join("save");
    r.auth.save_at_boundary(&dir)?;
    let reg = Arc::new(items()?);
    let mut blocks = Registry::new();
    mw_worldgen::Palette::register(&mut blocks).map_err(anyhow::Error::msg)?;
    let mut store = DirStore::open_readonly(&dir, &blocks)?;
    let chests =
        mw_save::paged_entries::read_records(&mut store, "chests", &mut Default::default())?
            .unwrap_or_default();
    let all = Containers::decode(&chests, reg.clone()).map_err(anyhow::Error::msg)?;
    let chest = all.get(CHEST).expect("chest");
    let count = |name: &str| chest.count_of(reg.id(name).expect("item").0);
    let record = store.read_state("authority-voyage")?.unwrap_or_default();
    // 远外域排在主维度前面：版本 8+时钟 8+条数 1+名长 1+名+长度 4。
    let start = 17 + 1 + "base:far".len();
    let len = u32::from_le_bytes(record[start..start + 4].try_into()?) as usize;
    let far = Station::decode(&record[start + 4..start + 4 + len]).map_err(anyhow::Error::msg)?;
    Ok((count("coke"), count("ore_tungsten"), far))
}

#[tokio::test]
async fn freight_lands_in_the_home_chest_and_the_port_recounts_drills() -> Result<()> {
    let r = rig(true).await?;
    join(&r.c).await?;
    // 存档里的时钟差 2 秒到下一次发射。
    tokio::time::sleep(std::time::Duration::from_secs(4)).await;
    let (coke, ore, far) = stored(&r)?;
    assert_eq!(ore, 300, "上一舱卸进箱子");
    assert_eq!(coke, 128 - 70, "下一舱的燃料从箱子里扣");
    assert_eq!(far.freight.pods.len(), 1, "下一舱在路上");

    r.c.submit_server_command(Mode::Tcp, OpId(1), "/give coke 100")
        .await?;
    join(&r.c).await?;
    assert!(right_click(&r.c, 2, AT).await, "起航去外域");
    join(&r.c).await?;
    assert!(right_click(&r.c, 3, PORT).await, "右键货运控制台");
    let (.., far) = stored(&r)?;
    assert_eq!((far.port, far.freight.drills), (Some(PORT), 2));
    Ok(())
}
