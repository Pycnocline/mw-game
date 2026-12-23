//! 联机载具：出发、驾驶、跟着车走、停回地上，放下整车，在车上挖放，以及崩溃重开后方块和物品不多也不少。

use anyhow::{anyhow, Context, Result};
use mw_network::{
    authority::{PlayerPose, VehicleAsk},
    identity::Identity,
    Mode,
};

mod garage;
#[allow(dead_code)]
mod support;
use garage::{
    blocks, car, gather, held, loose, make_save, make_save_with, planks_on_disk, Me, CORE, FLOOR,
};
use support::death::crash;

#[tokio::test]
async fn a_car_is_driven_parked_and_survives_a_crash() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let total = car().len();
    let planks = car().values().filter(|n| **n == "base:planks").count();

    let mut me = Me::join(&dir, &id, 1).await?;
    assert!(me.look(None).await?.vehicles.is_empty());
    // 点的不是核心：不出发，原因捎回来，只说一次。
    assert!(me.send(0, 0, [8, 6, 9]).await.is_err());
    assert!(me.look(None).await?.told.is_some());
    assert!(me.look(None).await?.told.is_none());

    me.send(0, 0, CORE).await?;
    let frame = me.look(None).await?;
    let [car] = &frame.vehicles[..] else {
        return Err(anyhow!("one vehicle, got {}", frame.vehicles.len()));
    };
    let car = car.clone();
    assert_eq!((frame.driving, car.driver), (Some(car.key), Some(7)));
    assert_eq!(car.blocks.as_ref().map(|b| b.cells.len()), Some(total));
    // 手里那份没过时，就不再带方块。
    let known = VehicleAsk {
        known: vec![(car.key, car.revision)],
        ..VehicleAsk::default()
    };
    let again = me.up.client.vehicles().fetch(Mode::Tcp, &known).await?;
    assert_eq!(again.vehicles[0].blocks, None);

    // 往北开，人跟着车走。
    let at = me.drive(&car, 1.0, 60).await?;
    let gone = me.look(None).await?.vehicles[0].pose.at;
    assert!(gone[2] < car.pose.at[2] - 6.0, "没开起来：{gone:?}");
    assert_eq!(at.aboard.map(|a| a.space), Some(car.key));
    assert!(f64::from(at.feet[2]) < car.pose.at[2] - 5.0, "人没跟上");

    // 没存过档就崩溃：方块都在车上，地上没有第二份。
    crash(me.up).await;
    let mut me = Me::join(&dir, &id, 100).await?;
    me.ticks(2)?;
    let frame = me.look(None).await?;
    assert_eq!(frame.vehicles.len(), 1, "车没回来");
    let car = frame.vehicles[0].clone();
    assert_eq!(car.blocks.as_ref().map(|b| b.cells.len()), Some(total));
    me.up.auth.save_at_boundary(&dir)?;
    assert_eq!(planks_on_disk(&dir)?, 0);

    // 停回地上再崩溃：车没了，方块都在地上。
    me.ticks(40)?;
    me.send(3, car.key, [0; 3]).await?;
    assert!(me.look(None).await?.vehicles.is_empty());
    crash(me.up).await;
    let me = Me::join(&dir, &id, 200).await?;
    me.ticks(2)?;
    assert!(me.look(None).await?.vehicles.is_empty());
    me.up.auth.save_at_boundary(&dir)?;
    assert_eq!(planks_on_disk(&dir)?, planks);
    me.up.handle.abort();
    Ok(())
}

#[tokio::test]
async fn a_kit_is_spent_once_and_the_truck_survives_a_crash() -> Result<()> {
    const KIT: &str = "vehicle_kit_truck";
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut me = Me::join(&dir, &id, 1).await?;
    // 空着手放不了。
    let north = [10, FLOOR + 1, 5];
    assert!(me.send(4, 0, north).await.is_err());
    me.give(KIT, 1).await?;
    assert_eq!(held(&me, KIT).await?, 1);
    // 抬到最高也还撞着场地上的小车：不扣物品。
    assert!(me.send(4, 0, [10, FLOOR - 1, 11]).await.is_err());
    assert!(me.look(None).await?.told.is_some());
    assert_eq!(held(&me, KIT).await?, 1);

    me.send(4, 0, north).await?;
    let frame = me.look(None).await?;
    let total = mw_vehicle_plan::plan("truck").map_or(0, |p| p.cells().count());
    assert_eq!(frame.vehicles.len(), 1);
    let cells = |f: &mw_network::authority::VehicleFrame| {
        f.vehicles[0].blocks.as_ref().map(|b| b.cells.len())
    };
    assert_eq!(cells(&frame), Some(total));
    assert_eq!(held(&me, KIT).await?, 0);

    // 没存过档就崩溃：车还在，物品没有回到背包。
    crash(me.up).await;
    let me = Me::join(&dir, &id, 100).await?;
    me.ticks(2)?;
    let frame = me.look(None).await?;
    assert_eq!(frame.vehicles.len(), 1);
    assert_eq!(cells(&frame), Some(total));
    assert_eq!(held(&me, KIT).await?, 0);
    me.up.handle.abort();
    Ok(())
}

#[tokio::test]
async fn blocks_are_dug_and_placed_aboard_and_survive_a_crash() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let (mut me, blocks) = (Me::join(&dir, &id, 1).await?, blocks()?);
    let total = car().len();
    me.send(0, 0, CORE).await?;
    let car = me.look(None).await?.vehicles[0].clone();
    let core = car.core.context("core")?;
    let beside = |d: [i32; 3]| [0, 1, 2].map(|i| core[i] + d[i]);
    let cells = |f: &mw_network::authority::VehicleFrame| {
        f.vehicles[0].blocks.as_ref().map(|b| b.cells.len())
    };
    // 站在车右边的地上：够不着左边的，够得着右边的，拆下来再补回去。
    let floor = beside([1, -1, -1]);
    assert!(me
        .edit(car.key, beside([-2, -1, -3]), 0, None)
        .await
        .is_err());
    assert!(me.look(None).await?.told.is_some());
    me.edit(car.key, floor, 0, None).await?;
    assert_eq!(cells(&me.look(None).await?), Some(total - 1));
    assert_eq!(held(&me, "plank").await?, 0, "先掉在地上");
    // 站在车外拆的掉在车外的地上，走近一步就捡得到。
    me.ticks(12)?;
    let feet = [11.5, FLOOR as f32 + 1.0, 9.0];
    let near = PlayerPose {
        feet,
        ..PlayerPose::default()
    };
    me.stand(near).await?;
    gather(&mut me, &blocks).await?;
    assert_eq!(held(&me, "plank").await?, 1);
    let inner = beside([0, -1, -1]);
    me.edit(car.key, inner, 0, Some((0, 0))).await?;
    assert_eq!(cells(&me.look(None).await?), Some(total));
    assert_eq!(held(&me, "plank").await?, 0);

    // 坐在驾驶位上挖掉旁边的地板：少一格，木板掉下去。
    me.drive(&car, 0.0, 2).await?;
    me.edit(car.key, floor, 2, None).await?;
    let frame = me.look(None).await?;
    assert_eq!(cells(&frame), Some(total - 1));
    assert!(frame.vehicles[0].revision > car.revision + 2);
    // 底板下面没东西接，落到车外的地上，不会跟着车穿进地里。
    me.ticks(12)?;
    let fell = loose(&mut me, &blocks).await?;
    assert!(matches!(fell[..], [ref d] if d.space_id.is_none() && d.pos_mm[1] >= 5000));
    assert_eq!(held(&me, "plank").await?, 0);
    me.give("plank", 1).await?;
    // 同一格挖不了第二次，物品也不会再多一份。
    assert!(me.edit(car.key, floor, 2, None).await.is_err());
    assert_eq!(held(&me, "plank").await?, 1);

    // 自己站着的地方放不下；空着的那格补得回去。
    let seat = beside([0, 0, 0]);
    assert!(me.edit(car.key, seat, 2, Some((0, 0))).await.is_err());
    let next = beside([0, -1, -1]);
    me.edit(car.key, next, 0, Some((0, 0))).await?;
    assert_eq!(cells(&me.look(None).await?), Some(total));
    assert_eq!(held(&me, "plank").await?, 0);
    assert!(me.edit(car.key, next, 0, Some((0, 0))).await.is_err());

    // 再挖一格后没存档就崩溃：车上少一格，地上多一件，不多不少。
    me.edit(car.key, floor, 2, None).await?;
    crash(me.up).await;
    let mut me = Me::join(&dir, &id, 100).await?;
    me.ticks(2)?;
    assert_eq!(cells(&me.look(None).await?), Some(total - 1));
    let fell = loose(&mut me, &blocks).await?;
    assert_eq!(fell.iter().map(|d| d.count).sum::<u32>(), 2);
    assert!(fell.iter().all(|d| d.space_id.is_none()));
    assert_eq!(held(&me, "plank").await?, 0);
    me.up.handle.abort();
    Ok(())
}

#[tokio::test]
async fn a_wall_keeps_people_on_the_ground_from_digging_the_car_behind_it() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let wall: Vec<_> = (FLOOR + 1..FLOOR + 6)
        .flat_map(|y| (5..=13).map(move |z| (mw_world::BlockPos::new(11, y, z), "base:stone")))
        .collect();
    make_save_with(&dir, [13, i64::from(FLOOR), 9], &wall, None)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut me = Me::join(&dir, &id, 1).await?;
    me.send(0, 0, CORE).await?;
    let car = me.look(None).await?.vehicles[0].clone();
    let core = car.core.context("core")?;
    let edge = [core[0] + 1, core[1] - 1, core[2]];
    assert!(me.edit(car.key, edge, 0, None).await.is_err());
    let told = me.look(None).await?.told.context("reason")?;
    assert!(told.contains("挡住"), "{told}");
    me.up.handle.abort();
    Ok(())
}
