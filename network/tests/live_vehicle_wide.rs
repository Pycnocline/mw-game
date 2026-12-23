//! 联机时占好几格的整机：地上朝哪边都能从背面接电，车上照常运转，命令可以落在占位格上，
//! 崩溃重开、停车都不多不少。

use anyhow::{anyhow, Context, Result};
use mw_factory_host::MachineWindow;
use mw_network::{authority::AuthorityCommand, identity::Identity, Mode};
use mw_session::OpId;
use mw_world::BlockPos;

mod garage;
#[allow(dead_code)]
mod support;
use garage::{blocks_with_machines, held, write_save, Me, CORE, FLOOR};
use support::death::crash;

/// 四格宽、三格高、两格深，主格在前排，电从背面的占位格接进来。
const MILL: &str = "base:crusher_t4";
const HOME: [i32; 3] = [0, 1, -2];
const BACK: [i32; 3] = [0, 1, -1];
const COAL: u32 = 64;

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
    let sent = c.submit_command(Mode::Tcp, OpId(me.op), &cmd).await;
    sent.with_context(|| format!("{at:?} {kind} {item}"))?;
    Ok(())
}

/// 还没动的煤和做好的煤粉；那一格没有机器时是 `None`。
async fn stock(me: &Me, at: [i32; 3]) -> Result<Option<(u32, u32)>> {
    let (_, snap) = me.up.client.fetch_machine(Mode::Tcp, at).await?;
    let Some(bytes) = snap.data else {
        return Ok(None);
    };
    let w = MachineWindow::decode(&bytes).map_err(|e| anyhow!(e))?;
    let sum = |list: &[(String, u32)], name: &str| {
        let mine = list.iter().filter(|(k, _)| k.ends_with(name));
        mine.map(|(_, n)| n).sum::<u32>()
    };
    Ok(Some((
        sum(&w.inputs, "coal"),
        sum(&w.outputs, "powder_coal"),
    )))
}

#[tokio::test]
async fn a_wide_machine_runs_aboard() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let put = |d: [i32; 3], name| {
        let at = [0, 1, 2].map(|i| CORE[i] + d[i]);
        (BlockPos::new(at[0], at[1], at[2]), name)
    };
    let extra = [
        put(HOME, MILL),
        put([-1, 1, 0], "base:cable_t4"),
        put([-1, 0, 0], "base:creative_source"),
    ];
    let spawn = [12, i64::from(FLOOR), 9];
    write_save(&dir, &blocks_with_machines()?, spawn, &extra, None)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut me = Me::join(&dir, &id, 1).await?;
    me.ticks(2)?;
    me.give("coal", COAL).await.context("give")?;
    me.send(0, 0, CORE).await.context("launch")?;
    let car = me.look(None).await?.vehicles[0].clone();
    let core = car.core.context("core")?;
    let spot = |d: [i32; 3]| {
        let c = [0, 1, 2].map(|i| core[i] + d[i]);
        let p = mw_fleet::pocket(mw_fleet::SpaceKey(car.key), BlockPos::new(c[0], c[1], c[2]));
        [p.x, p.y, p.z]
    };
    let (front, back) = (spot(HOME), spot(BACK));
    me.drive(&car, 0.0, 2).await?;

    work(&mut me, back, 0, "coal", COAL).await?;
    assert_eq!(held(&me, "coal").await?, 0);
    me.drive(&car, 0.5, 60).await?;
    let (left, made) = stock(&me, front).await?.context("主格")?;
    assert!(made > 0 && left < COAL, "车上没转：{left} {made}");
    assert_eq!(
        stock(&me, back).await?,
        Some((left, made)),
        "占位格是同一台"
    );
    work(&mut me, back, 2, "powder_coal", 1).await?;
    assert_eq!(held(&me, "powder_coal").await?, 1);

    let before = stock(&me, back).await?.context("机器")?;
    crash(me.up).await;
    let mut me = Me::join(&dir, &id, 1000).await?;
    me.ticks(2)?;
    me.drive(&car, 0.0, 140).await?;
    assert_eq!(held(&me, "powder_coal").await?, 1);
    let after = stock(&me, back).await?.context("重开后机器还在")?;
    assert!(after.1 > before.1, "重开后不转了：{before:?} {after:?}");

    // 停回地上还是同一台整机，继续有东西。
    let pose = me.look(None).await?.vehicles[0].pose;
    let guess = [0, 1, 2].map(|i| f64::from(core[i] + BACK[i]) + 0.5);
    let guess = pose.point_out(guess).map(|v| v.floor() as i32);
    me.send(3, car.key, [0; 3]).await?;
    me.ticks(2)?;
    let mut parked = None;
    for n in 0..27 {
        let near = [n % 3 - 1, n / 9 - 1, n / 3 % 3 - 1];
        let near = [0, 1, 2].map(|i| guess[i] + near[i]);
        // 旁边的电源也有窗口，里面是空的。
        parked = parked.or(stock(&me, near).await?.filter(|s| *s != (0, 0)));
    }
    let (left, made) = parked.context("停车后找不到机器")?;
    assert!(
        left <= after.0 && made >= after.1,
        "{after:?} {left} {made}"
    );
    me.up.handle.abort();
    Ok(())
}

#[tokio::test]
async fn a_wide_machine_on_the_ground_works_from_any_cell_whichever_way_it_faces() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let at = |x, z| BlockPos::new(x, FLOOR + 1, z);
    // 朝北的深处在南边；朝南的转了半圈，深处在北边。
    let extra = [
        (at(-3, -2), MILL),
        (at(-3, 0), "base:cable_t4"),
        (at(-2, 0), "base:creative_source"),
        (at(-3, 3), "base:crusher_t4:south"),
        (at(-3, 1), "base:cable_t4"),
    ];
    // 进服时站在原点。
    let spawn = [0, i64::from(FLOOR) + 1, 0];
    write_save(&dir, &blocks_with_machines()?, spawn, &extra, None)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut me = Me::join(&dir, &id, 1).await?;
    me.ticks(2)?;
    me.give("coal", 40).await?;
    let backs = [[-2, FLOOR + 1, -1], [-1, FLOOR + 1, 2]];
    for back in backs {
        work(&mut me, back, 0, "coal", 20).await?;
    }
    me.ticks(60)?;
    for back in backs {
        let (left, made) = stock(&me, back).await?.context("占位格")?;
        assert!(made > 0 && left < 20, "{back:?} 没转：{left} {made}");
    }
    me.up.handle.abort();
    Ok(())
}
