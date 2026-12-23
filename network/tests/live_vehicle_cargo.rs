//! 联机时载具带着箱子走：车上放箱子、存取、停回地上、再出发、撞崩重开和挖掉，东西不多也不少。

use anyhow::{anyhow, Context, Result};
use mw_fleet::{pocket, SpaceKey};
use mw_mod_containers::Containers;
use mw_network::{identity::Identity, Mode};
use mw_world::BlockPos;

mod garage;
#[allow(dead_code)]
mod support;
use garage::{blocks, gather, held, make_save, make_save_with, Me, CORE, FLOOR};
use support::death::crash;

/// 箱子里共有几件东西；没有箱子时是 `None`。
async fn inside(me: &Me, at: [i32; 3]) -> Result<Option<u32>> {
    let (_, snap) = me.up.client.fetch_container(Mode::Tcp, at).await?;
    let Some(bytes) = snap.data else {
        return Ok(None);
    };
    let all = Containers::decode(&bytes, support::chests::items()).map_err(|e| anyhow!(e))?;
    let slots = all.get(at).context("chest")?.keyed();
    Ok(Some(slots.iter().flatten().map(|(_, n)| n).sum()))
}

/// 载具里一格的箱子记在哪。
fn pouch(key: u32, c: [i32; 3]) -> [i32; 3] {
    let p = pocket(SpaceKey(key), BlockPos::new(c[0], c[1], c[2]));
    [p.x, p.y, p.z]
}

/// 放回地上时会对齐到格子，翻倒的残骸还会转个方向，所以在估计位置周围找。
async fn nearby(me: &Me, at: [i32; 3]) -> Result<Option<[i32; 3]>> {
    for n in 0..7 * 7 * 5 {
        let spot = [at[0] + n % 7 - 3, at[1] + n / 49 - 2, at[2] + n / 7 % 7 - 3];
        let (_, snap) = me.up.client.fetch_container(Mode::Tcp, spot).await?;
        if snap.data.is_some() {
            return Ok(Some(spot));
        }
    }
    Ok(None)
}

#[tokio::test]
async fn a_chest_rides_along_and_loses_nothing() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut me = Me::join(&dir, &id, 1).await?;
    me.give("chest", 1).await?;
    me.send(0, 0, CORE).await?;
    let car = me.look(None).await?.vehicles[0].clone();
    let core = car.core.context("core")?;
    let beside = |d: [i32; 3]| [0, 1, 2].map(|i| core[i] + d[i]);
    // 坐在车上放一个箱子，把手里的圆石放进去。
    let here = beside([1, 0, 0]);
    let bag = pouch(car.key, here);
    assert!(me.shift(bag, 1, 0, 1).await.is_err(), "那里还没有箱子");
    me.drive(&car, 0.0, 2).await?;
    me.edit(car.key, beside([1, -1, 0]), 2, Some((0, 0)))
        .await?;
    assert_eq!(inside(&me, bag).await?, Some(0));
    me.give("cobble", 20).await?;
    me.shift(bag, 1, 1, 12).await?;
    assert_eq!(inside(&me, bag).await?, Some(12));
    me.shift(bag, 0, 1, 2).await?;
    assert_eq!(inside(&me, bag).await?, Some(10));
    // 上锁一类的操作不收。
    assert!(me.shift(bag, 6, 0, 0).await.is_err());

    // 开出去再崩溃：箱子和里面的东西都在车上。
    me.drive(&car, 1.0, 40).await?;
    assert_eq!(inside(&me, bag).await?, Some(10));
    me.drive(&car, 0.0, 60).await?;
    crash(me.up).await;
    let mut me = Me::join(&dir, &id, 100).await?;
    me.ticks(2)?;
    let car = me.look(None).await?.vehicles[0].clone();
    me.drive(&car, 0.0, 40).await?;
    assert_eq!(inside(&me, bag).await?, Some(10));

    // 停回地上：东西跟着箱子到了地上，口袋空了。
    let pose = me.look(None).await?.vehicles[0].pose;
    let guess = pose.point_out(here.map(|v| f64::from(v) + 0.5));
    let guess = guess.map(|v| v.floor() as i32);
    me.send(3, car.key, [0; 3]).await?;
    assert!(me.look(None).await?.vehicles.is_empty());
    let spot = nearby(&me, guess).await?.context("箱子没落地")?;
    assert_eq!(inside(&me, spot).await?, Some(10));
    assert!(inside(&me, bag).await.map_or(true, |n| n.is_none()));
    crash(me.up).await;
    let mut me = Me::join(&dir, &id, 200).await?;
    assert_eq!(inside(&me, spot).await?, Some(10));

    // 带着装了东西的箱子再出发，然后在车上挖掉它：箱子和石头都进背包。
    let seat = [spot[0] - 1, spot[1], spot[2]];
    me.send(0, 0, seat).await?;
    let car = me.look(None).await?.vehicles[0].clone();
    assert_eq!(inside(&me, spot).await?, None);
    let core = car.core.context("core")?;
    let here = [core[0] + 1, core[1], core[2]];
    let bag = pouch(car.key, here);
    me.drive(&car, 0.0, 2).await?;
    assert_eq!(inside(&me, bag).await?, Some(10));
    me.edit(car.key, here, 0, None).await?;
    assert!(inside(&me, bag).await.map_or(true, |n| n.is_none()));
    gather(&mut me, &blocks()?).await?;
    let bag = (held(&me, "chest").await?, held(&me, "cobble").await?);
    assert_eq!(bag, (1, 20));
    me.up.handle.abort();
    Ok(())
}

/// 熔炉四格各是什么。
async fn furnace(me: &Me, at: [i32; 3]) -> Result<Vec<Option<(String, u32)>>> {
    let (_, snap) = me.up.client.fetch_container(Mode::Tcp, at).await?;
    let mut all = Containers::new(support::chests::items());
    all.decode_furnaces(&snap.data.context("furnace")?)
        .map_err(|e| anyhow!(e))?;
    let slots = all.get(at).context("furnace")?.keyed();
    let name = |s: Option<(mw_runtime::action::ResKey, u32)>| s.map(|(k, n)| (k.item, n));
    Ok(slots.into_iter().map(name).collect())
}

#[tokio::test]
async fn a_furnace_burns_on_the_road_and_goes_with_the_piece_that_breaks_off() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut me = Me::join(&dir, &id, 1).await?;
    me.give("furnace", 1).await?;
    me.send(0, 0, CORE).await?;
    let car = me.look(None).await?.vehicles[0].clone();
    let core = car.core.context("core")?;
    let beside = |d: [i32; 3]| [0, 1, 2].map(|i| core[i] + d[i]);
    me.drive(&car, 0.0, 2).await?;

    // 熔炉放在右后轮的支架上，点着火上路。
    me.edit(car.key, beside([2, -1, 1]), 2, Some((0, 0)))
        .await?;
    let on_arm = pouch(car.key, beside([2, 0, 1]));
    me.give("coal", 1).await?;
    me.shift(on_arm, 1, 2, 1).await?;
    me.give("iron_ore", 3).await?;
    me.shift(on_arm, 1, 0, 3).await?;
    me.drive(&car, 0.3, 100).await?;
    me.drive(&car, 0.0, 130).await?;
    let slots = furnace(&me, on_arm).await?;
    let ore = slots[0].as_ref().map_or(0, |s| s.1);
    assert!(
        ore < 3 && slots.iter().skip(1).any(Option::is_some),
        "没烧：{slots:?}"
    );

    // 挖断支架：断下来的那截带着熔炉和里面的东西，火没灭。
    me.edit(car.key, beside([1, -1, 1]), 0, None).await?;
    let frame = me.look(None).await?;
    assert_eq!(frame.vehicles.len(), 2);
    let piece = frame.vehicles.iter().find(|v| v.key != car.key);
    let piece = piece.context("piece")?;
    let there = pouch(piece.key, beside([2, 0, 1]));
    assert_eq!(furnace(&me, there).await?, slots);
    assert!(furnace(&me, on_arm).await.is_err());
    crash(me.up).await;
    let mut me = Me::join(&dir, &id, 100).await?;
    me.ticks(1)?;
    // 残骸停稳以后放回地上，熔炉接着烧。
    me.drive(&car, 0.0, 280).await?;
    let frame = me.look(None).await?;
    assert_eq!(frame.vehicles.len(), 1, "残骸还没放回地上");
    let spot = piece
        .pose
        .point_out(beside([2, 0, 1]).map(|v| f64::from(v) + 0.5));
    let spot = nearby(&me, spot.map(|v| v.floor() as i32)).await?;
    let later = furnace(&me, spot.context("熔炉没落地")?).await?;
    let left = later[0].as_ref().map_or(0, |s| s.1);
    assert!(left < ore, "断下来以后不烧了：{later:?}");
    me.up.handle.abort();
    Ok(())
}

/// 地上一共有几个圆石。
async fn on_ground(me: &Me, op: u64) -> Result<u32> {
    let blocks = garage::blocks()?;
    let mut n = 0;
    for (i, pos) in (0..).zip(garage::chunks()) {
        let op = mw_session::OpId(op + i);
        let c = &me.up.client;
        let (_, _, view) = c
            .fetch_scene(Mode::Tcp, op, pos, None, &blocks, None)
            .await?;
        let stones = view.drops().filter(|d| d.item.ends_with("cobble"));
        n += stones.map(|d| d.count).sum::<u32>();
    }
    Ok(n)
}

#[tokio::test]
async fn a_smashed_chest_spills_and_a_worn_tool_comes_back_once() -> Result<()> {
    use mw_mod_containers::{commit, ContainersStage, Write};
    use mw_runtime::action::ResKey;
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    // 二十几格高处的一根柱子上站着人，旁边悬着核心、发动机和一只箱子。
    let top = BlockPos::new(10, 28, 9);
    let chest = [top.x, top.y - 1, top.z];
    let mut extra: Vec<_> = (FLOOR..27)
        .map(|y| (BlockPos::new(12, y, 9), "base:stone"))
        .collect();
    extra.push((top, "base:vehicle_core"));
    extra.push((top.offset([0, -1, 0]), "base:chest"));
    extra.push((top.offset([0, 1, 0]), "base:vehicle_engine"));
    let mut slots = vec![None; 27];
    slots[0] = Some((ResKey::plain("cobble"), 20));
    let worn = vec![("tool.wear".into(), vec![7, 0])];
    slots[1] = Some((ResKey::new("iron_pick", worn), 1));
    let mut boxes = Containers::new(support::chests::items());
    let mut stage = ContainersStage::default();
    stage.put(chest, Write::Image(slots));
    commit(&mut boxes, stage, 0);
    let bytes = boxes.encode().map_err(|e| anyhow!("{e:?}"))?;
    make_save_with(&dir, [12, 26, 9], &extra, Some(bytes))?;

    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut me = Me::join(&dir, &id, 1).await?;
    assert_eq!(inside(&me, chest).await?, Some(21));
    me.send(0, 0, [top.x, top.y, top.z]).await?;
    assert_eq!(inside(&me, chest).await?, None);
    // 摔下去：圆石撒在地上，磨损过的镐掉不了地，还给柱子上的人。
    me.ticks(100)?;
    assert_eq!(on_ground(&me, 500).await?, 20);
    assert_eq!(held(&me, "iron_pick").await?, 1);
    crash(me.up).await;
    let me = Me::join(&dir, &id, 1000).await?;
    me.ticks(60)?;
    assert_eq!(held(&me, "iron_pick").await?, 1);
    assert_eq!(on_ground(&me, 1500).await?, 20);
    me.up.handle.abort();
    Ok(())
}
