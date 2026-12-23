//! 联机时的电动载具：停在站台边用站台的电，崩溃重开后接着用；开走靠车上自己的发电机，油烧完就停。

use anyhow::{anyhow, Context, Result};
use mw_factory_host::MachineWindow;
use mw_fleet::{pocket, SpaceKey};
use mw_network::{
    authority::{AuthorityCommand, VehicleView},
    identity::Identity,
    Mode,
};
use mw_session::OpId;
use mw_world::BlockPos;

mod garage;
#[allow(dead_code)]
mod support;
use garage::{blocks_with_machines, write_save, Me, CORE, FLOOR};
use support::death::crash;

/// 坐标相对核心。电动机占着原来发动机的位置，电缆挨着电动机、发电机、粉碎机和充电口。
const MOTOR: [i32; 3] = [0, 0, -2];
const WIRE: [i32; 3] = [0, 0, -1];
const ENGINE: [i32; 3] = [0, 1, -1];
const MILL: [i32; 3] = [-1, 0, -1];
const PLUG: [i32; 3] = [1, 0, -1];
/// 站台隔一格正对着：充电口、电缆、发电机。
const SHED_PLUG: [i32; 3] = [3, 0, -1];
const SHED_WIRE: [i32; 3] = [4, 0, -1];
const SHED_ENGINE: [i32; 3] = [5, 0, -1];

fn at(core: [i32; 3], d: [i32; 3]) -> [i32; 3] {
    [0, 1, 2].map(|i| core[i] + d[i])
}

fn pouch(car: &VehicleView, d: [i32; 3]) -> Result<[i32; 3]> {
    let [x, y, z] = at(car.core.context("core")?, d);
    let p = pocket(SpaceKey(car.key), BlockPos::new(x, y, z));
    Ok([p.x, p.y, p.z])
}

/// 往机器里放料（`kind` 为 0）或往发电机里加煤（1）。
async fn coal(me: &mut Me, at: [i32; 3], kind: u8, count: u32) -> Result<()> {
    me.give("coal", count).await?;
    me.op += 1;
    let cmd = AuthorityCommand::Factory {
        pos: at,
        kind,
        item: "coal".into(),
        count,
        expect_rev: 0,
    };
    let c = &me.up.client;
    c.submit_command(Mode::Tcp, OpId(me.op), &cmd).await?;
    Ok(())
}

async fn window(me: &Me, at: [i32; 3]) -> Result<MachineWindow> {
    let (_, snap) = me.up.client.fetch_machine(Mode::Tcp, at).await?;
    MachineWindow::decode(&snap.data.context("没有机器")?).map_err(|e| anyhow!(e))
}

/// 粉碎机做好了几份。
async fn made(me: &Me, at: [i32; 3]) -> Result<u32> {
    Ok(window(me, at).await?.outputs.iter().map(|(_, n)| n).sum())
}

/// 按着油门开一会儿，返回走了多远。
async fn go(me: &mut Me, car: &VehicleView, n: usize) -> Result<f64> {
    let from = me.look(None).await?.vehicles[0].pose.at;
    me.drive(car, 1.0, n).await?;
    let to = me.look(None).await?.vehicles[0].pose.at;
    Ok((to[0] - from[0]).hypot(to[2] - from[2]))
}

#[tokio::test]
async fn a_motor_car_uses_station_power_then_its_own() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let put = |d, name| {
        let [x, y, z] = at(CORE, d);
        (BlockPos::new(x, y, z), name)
    };
    let extra = [
        put(MOTOR, "base:vehicle_motor"),
        put(WIRE, "base:cable_t1"),
        put(ENGINE, "base:generator"),
        put(MILL, "base:crusher"),
        put(PLUG, "base:dock_power:east"),
        put(SHED_PLUG, "base:dock_power:west"),
        put(SHED_WIRE, "base:cable_t1"),
        put(SHED_ENGINE, "base:generator"),
    ];
    let spawn = [12, i64::from(FLOOR), 9];
    write_save(&dir, &blocks_with_machines()?, spawn, &extra, None)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut me = Me::join(&dir, &id, 1).await?;
    me.ticks(2)?;
    coal(&mut me, at(CORE, SHED_ENGINE), 1, 4).await?;
    me.send(0, 0, CORE).await?;
    let car = me.look(None).await?.vehicles[0].clone();
    let mill = pouch(&car, MILL)?;
    me.drive(&car, 0.0, 2).await?;
    coal(&mut me, mill, 0, 12).await?;
    me.drive(&car, 0.0, 100).await?;
    let first = made(&me, mill).await?;
    assert!(first > 0, "车上的机器没有用上站台的电");
    let gauge = me.look(None).await?.gauge;
    assert!(gauge.plugged && gauge.power.is_none(), "{gauge:?}");
    crash(me.up).await;
    let mut me = Me::join(&dir, &id, 1000).await?;
    me.ticks(2)?;
    me.send(1, car.key, [0; 3]).await?;
    assert!(made(&me, mill).await? >= first, "做好的没了");
    me.drive(&car, 0.0, 140).await?;
    let second = made(&me, mill).await?;
    assert!(second > first, "重开后没有接着用站台的电：{first} {second}");

    // 车上的发电机没有煤：离开站台就没电，机器停下，车也开不动。
    let left = go(&mut me, &car, 70).await?;
    assert!(left > 1.0, "站台的电也能让车起步：{left}");
    me.drive(&car, 0.0, 60).await?;
    let gone = made(&me, mill).await?;
    let stuck = go(&mut me, &car, 40).await?;
    assert!(stuck < 0.3, "没电还在走：{left} {stuck}");
    assert_eq!(made(&me, mill).await?, gone);
    let gauge = me.look(None).await?.gauge;
    assert_eq!((gauge.plugged, gauge.power), (false, Some(0)));
    // 加上煤就能接着开。
    coal(&mut me, pouch(&car, ENGINE)?, 1, 4).await?;
    let far = go(&mut me, &car, 20).await?;
    assert!(far > 1.0, "有电也不走：{far}");
    me.up.handle.abort();
    Ok(())
}
