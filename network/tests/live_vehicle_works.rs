//! 联机时载具带着工厂机器走：先停工，里面的东西跟着走，崩溃重开、停车、挖掉和摔碎都不多不少。

use anyhow::{anyhow, Context, Result};
use mw_factory_host::MachineWindow;
use mw_network::{authority::AuthorityCommand, identity::Identity, Mode};
use mw_session::OpId;
use mw_world::BlockPos;

mod garage;
#[allow(dead_code)]
mod support;
use garage::{blocks_with_machines, gather, held, write_save, Me, CORE, FLOOR};
use support::death::crash;

/// 那一格的机器里有几块铜矿石；没有机器时是 `None`。
async fn ore(me: &Me, at: [i32; 3]) -> Result<Option<u32>> {
    let (_, snap) = me.up.client.fetch_machine(Mode::Tcp, at).await?;
    let Some(bytes) = snap.data else {
        return Ok(None);
    };
    let w = MachineWindow::decode(&bytes).map_err(|e| anyhow!(e))?;
    let ores = w.inputs.iter().filter(|(k, _)| k.ends_with("copper_ore"));
    Ok(Some(ores.map(|(_, n)| n).sum()))
}

/// 往机器里放（`kind` 为 0）、往发电机里加燃料（1）、取成品（2）。
async fn work(me: &mut Me, at: [i32; 3], kind: u8, item: &str, count: u32) -> Result<()> {
    me.op += 1;
    let cmd = AuthorityCommand::Factory {
        pos: at,
        kind,
        item: item.into(),
        count,
        expect_rev: 0,
    };
    let c = &me.up.client;
    c.submit_command(Mode::Tcp, OpId(me.op), &cmd).await?;
    Ok(())
}

async fn insert(me: &mut Me, at: [i32; 3], count: u32) -> Result<()> {
    me.give("copper_ore", count).await?;
    work(me, at, 0, "copper_ore", count).await
}

/// 粉碎机里还没动的煤、在做的煤和做好的煤粉。
async fn coal(me: &Me, at: [i32; 3]) -> Result<(u32, u32, u32)> {
    let (_, snap) = me.up.client.fetch_machine(Mode::Tcp, at).await?;
    let w = MachineWindow::decode(&snap.data.context("没有机器")?).map_err(|e| anyhow!(e))?;
    let sum = |list: &[(String, u32)], name: &str| {
        let mine = list.iter().filter(|(k, _)| k.ends_with(name));
        mine.map(|(_, n)| n).sum::<u32>()
    };
    let doing = u32::from(w.progress.1 > 0);
    Ok((
        sum(&w.inputs, "coal"),
        doing,
        sum(&w.outputs, "powder_coal"),
    ))
}

fn pouch(key: u32, c: [i32; 3]) -> [i32; 3] {
    let p = mw_fleet::pocket(mw_fleet::SpaceKey(key), BlockPos::new(c[0], c[1], c[2]));
    [p.x, p.y, p.z]
}

/// 停车时会对齐到格子，在估计位置周围找机器。
async fn nearby(me: &Me, at: [i32; 3]) -> Result<Option<[i32; 3]>> {
    for n in 0..5 * 5 * 5 {
        let spot = [at[0] + n % 5 - 2, at[1] + n / 25 - 2, at[2] + n / 5 % 5 - 2];
        if ore(me, spot).await?.is_some() {
            return Ok(Some(spot));
        }
    }
    Ok(None)
}

/// 地上一共有几块铜矿石。
async fn on_ground(me: &Me, op: u64) -> Result<u32> {
    let blocks = blocks_with_machines()?;
    let mut n = 0;
    for (i, pos) in (0..).zip(garage::chunks()) {
        let op = OpId(op + i);
        let c = &me.up.client;
        let (_, _, view) = c
            .fetch_scene(Mode::Tcp, op, pos, None, &blocks, None)
            .await?;
        let ores = view.drops().filter(|d| d.item.ends_with("copper_ore"));
        n += ores.map(|d| d.count).sum::<u32>();
    }
    Ok(n)
}

#[tokio::test]
async fn a_machine_rides_along_idle_and_keeps_what_is_inside() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let at = [CORE[0] + 1, CORE[1], CORE[2]];
    let crusher = (BlockPos::new(at[0], at[1], at[2]), "base:crusher");
    // 底座登记表里没有电池，它也得跟着走。
    let cell = (BlockPos::new(CORE[0] - 1, CORE[1], CORE[2]), "base:battery");
    let spawn = [12, i64::from(FLOOR), 9];
    let extra = [crusher, cell];
    write_save(&dir, &blocks_with_machines()?, spawn, &extra, None)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut me = Me::join(&dir, &id, 1).await?;
    me.ticks(2)?;
    insert(&mut me, at, 5).await?;
    assert_eq!(ore(&me, at).await?, Some(5));

    // 带着机器出发，机器不留在原地；开一段再崩溃。
    me.send(0, 0, CORE).await?;
    let car = me.look(None).await?.vehicles[0].clone();
    me.ticks(1)?;
    assert_eq!(ore(&me, at).await?, None);
    let core = car.core.context("core")?;
    let here = [core[0] + 1, core[1], core[2]];
    me.drive(&car, 1.0, 40).await?;
    me.drive(&car, 0.0, 60).await?;
    crash(me.up).await;
    let mut me = Me::join(&dir, &id, 100).await?;
    me.ticks(2)?;
    let car = me.look(None).await?.vehicles[0].clone();
    me.drive(&car, 0.0, 40).await?;

    // 停回地上，矿石还在机器里；再崩溃一次也在。
    let pose = me.look(None).await?.vehicles[0].pose;
    let guess = pose.point_out(here.map(|v| f64::from(v) + 0.5));
    me.send(3, car.key, [0; 3]).await?;
    assert!(me.look(None).await?.vehicles.is_empty());
    me.ticks(2)?;
    let guess = guess.map(|v| v.floor() as i32);
    let spot = nearby(&me, guess).await?.context("机器没落地")?;
    assert_eq!(ore(&me, spot).await?, Some(5));
    crash(me.up).await;
    let mut me = Me::join(&dir, &id, 200).await?;
    me.ticks(2)?;
    assert_eq!(ore(&me, spot).await?, Some(5));

    // 再出发，在车上挖掉它：机器进背包，矿石掉在脚边，只有一份。
    me.send(0, 0, [spot[0] - 1, spot[1], spot[2]]).await?;
    let car = me.look(None).await?.vehicles[0].clone();
    let core = car.core.context("core")?;
    let here = [core[0] + 1, core[1], core[2]];
    me.drive(&car, 0.0, 2).await?;
    // 电池一路跟着，挖下来能再放回车上。
    let cell = [core[0] - 1, core[1], core[2]];
    let under = [cell[0], cell[1] - 1, cell[2]];
    me.edit(car.key, cell, 0, None).await?;
    let blocks = blocks_with_machines()?;
    gather(&mut me, &blocks).await?;
    assert_eq!(held(&me, "battery").await?, 1);
    me.edit(car.key, under, 2, Some((0, 0))).await?;
    assert_eq!(held(&me, "battery").await?, 0);
    me.edit(car.key, here, 0, None).await?;
    gather(&mut me, &blocks).await?;
    assert_eq!(held(&me, "crusher").await?, 1);
    let all = held(&me, "copper_ore").await? + on_ground(&me, 1000).await?;
    assert_eq!(all, 5);
    crash(me.up).await;
    let me = Me::join(&dir, &id, 2000).await?;
    me.ticks(2)?;
    let all = held(&me, "copper_ore").await? + on_ground(&me, 3000).await?;
    assert_eq!(all, 5);
    me.up.handle.abort();
    Ok(())
}

#[tokio::test]
async fn a_smashed_machine_spills_what_is_inside_once() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    // 三十几格高处的一根柱子上站着人，旁边悬着核心、发动机和一台机器。
    let top = BlockPos::new(10, 40, 9);
    let at = [top.x, top.y - 1, top.z];
    let mut extra: Vec<_> = (FLOOR..39)
        .map(|y| (BlockPos::new(12, y, 9), "base:stone"))
        .collect();
    extra.push((top, "base:vehicle_core"));
    extra.push((top.offset([0, -1, 0]), "base:crusher"));
    extra.push((top.offset([0, 1, 0]), "base:vehicle_engine"));
    // 压上几块铁，落地才够重。
    let iron = (2..5).map(|y| (top.offset([0, y, 0]), "base:iron_block"));
    extra.extend(iron);
    write_save(&dir, &blocks_with_machines()?, [12, 38, 9], &extra, None)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut me = Me::join(&dir, &id, 1).await?;
    me.ticks(2)?;
    insert(&mut me, at, 6).await?;
    me.send(0, 0, [top.x, top.y, top.z]).await?;
    assert_eq!(on_ground(&me, 300).await?, 0);
    me.ticks(100)?;
    assert_eq!(on_ground(&me, 500).await?, 6);
    crash(me.up).await;
    let me = Me::join(&dir, &id, 1000).await?;
    me.ticks(60)?;
    assert_eq!(on_ground(&me, 1500).await?, 6);
    me.up.handle.abort();
    Ok(())
}

#[tokio::test]
async fn machines_run_aboard_and_their_windows_open() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let put = |d: [i32; 3], name| {
        let at = [0, 1, 2].map(|i| CORE[i] + d[i]);
        (BlockPos::new(at[0], at[1], at[2]), name)
    };
    let extra = [
        put([1, 0, 1], "base:generator"),
        put([0, 0, 1], "base:cable_t1"),
        put([-1, 0, 1], "base:crusher"),
    ];
    let spawn = [12, i64::from(FLOOR), 9];
    write_save(&dir, &blocks_with_machines()?, spawn, &extra, None)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut me = Me::join(&dir, &id, 1).await?;
    me.ticks(2)?;
    me.give("coal", 30).await?;
    me.send(0, 0, CORE).await?;
    let car = me.look(None).await?.vehicles[0].clone();
    let core = car.core.context("core")?;
    let beside = |d: [i32; 3]| pouch(car.key, [0, 1, 2].map(|i| core[i] + d[i]));
    let (power, mill) = (beside([1, 0, 1]), beside([-1, 0, 1]));
    me.drive(&car, 0.0, 2).await?;

    // 在车上加燃料、放料，开着的时候接着做。
    work(&mut me, power, 1, "coal", 10).await?;
    work(&mut me, mill, 0, "coal", 12).await?;
    me.drive(&car, 0.5, 60).await?;
    let (left, doing, made) = coal(&me, mill).await?;
    assert!(made > 0, "车上没做出来：{left} {doing} {made}");
    assert_eq!(left + doing + made, 12);
    // 取一份出来，再崩溃：机器和背包都不多不少，重开后接着做。
    work(&mut me, mill, 2, "powder_coal", 1).await?;
    assert_eq!(held(&me, "powder_coal").await?, 1);
    let before = coal(&me, mill).await?;
    me.drive(&car, 0.0, 5).await?;
    crash(me.up).await;
    let mut me = Me::join(&dir, &id, 1000).await?;
    me.ticks(2)?;
    // 世界时钟从上次存档接着走，追上工厂以后机器才动。
    me.drive(&car, 0.0, 140).await?;
    assert_eq!(held(&me, "powder_coal").await?, 1);
    let (left, doing, made) = coal(&me, mill).await?;
    assert_eq!(left + doing + made, 11);
    assert!(made > before.2, "重开后不转了：{before:?} {made}");

    // 停回地上，内容还在。
    let at = [core[0] - 1, core[1], core[2] + 1];
    let pose = me.look(None).await?.vehicles[0].pose;
    let guess = pose.point_out(at.map(|v| f64::from(v) + 0.5));
    me.send(3, car.key, [0; 3]).await?;
    me.ticks(2)?;
    let guess = guess.map(|v| v.floor() as i32);
    let mut total = None;
    for n in 0..27 {
        let spot = [
            guess[0] + n % 3 - 1,
            guess[1] + n / 9 - 1,
            guess[2] + n / 3 % 3 - 1,
        ];
        if let Ok((left, doing, made)) = coal(&me, spot).await {
            if left + doing + made > 0 {
                total = Some(left + doing + made);
            }
        }
    }
    assert_eq!(total, Some(11));
    me.up.handle.abort();
    Ok(())
}
