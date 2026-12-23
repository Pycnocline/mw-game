//! 联机时载具停在站台边，对接口自己装卸货：崩溃重开不多不少，开走就停。

use anyhow::{anyhow, Context, Result};
use mw_fleet::{pocket, SpaceKey};
use mw_mod_containers::{commit, dock::DOCK_SLOTS, Containers, ContainersStage, Write};
use mw_network::{authority::VehicleView, identity::Identity, Mode};
use mw_runtime::action::ResKey;
use mw_world::BlockPos;
use std::path::Path;

mod garage;
#[allow(dead_code)]
mod support;
use garage::{blocks, write_save, Me, CORE, FLOOR};
use support::death::crash;

/// 坐标相对核心。车的右边一发一收，站台隔一格正对着。
const OUT: [i32; 3] = [1, 0, 0];
const IN: [i32; 3] = [1, 0, -1];
const SHED_IN: [i32; 3] = [3, 0, 0];
const SHED_OUT: [i32; 3] = [3, 0, -1];

fn at(core: [i32; 3], d: [i32; 3]) -> [i32; 3] {
    [0, 1, 2].map(|i| core[i] + d[i])
}

/// 车上的发货口有 40 件，站台的发货口有 300 件。
fn save(dir: &Path) -> Result<()> {
    let mut boxes = Containers::new(support::chests::items());
    let mut stage = ContainersStage::default();
    for (d, n) in [(OUT, 40), (IN, 0), (SHED_IN, 0), (SHED_OUT, 300)] {
        let all = (0..DOCK_SLOTS as u32).map(|i| {
            let left = u32::saturating_sub(n, i * 40).min(40);
            (left > 0).then(|| (ResKey::plain("cobble"), left))
        });
        stage.put(at(CORE, d), Write::Image(all.collect()));
    }
    commit(&mut boxes, stage, 0);
    let bytes = boxes.encode().map_err(|e| anyhow!("{e:?}"))?;
    let put = |d, name| {
        let [x, y, z] = at(CORE, d);
        (BlockPos::new(x, y, z), name)
    };
    let extra = [
        put(OUT, "base:dock_out:east"),
        put(IN, "base:dock_in:east"),
        put(SHED_IN, "base:dock_in:west"),
        put(SHED_OUT, "base:dock_out:west"),
    ];
    let spawn = [12, i64::from(FLOOR), 9];
    write_save(dir, &blocks()?, spawn, &extra, Some(bytes))
}

async fn inside(me: &Me, at: [i32; 3]) -> Result<u32> {
    let (_, snap) = me.up.client.fetch_container(Mode::Tcp, at).await?;
    let bytes = snap.data.with_context(|| format!("{at:?} 没有箱子"))?;
    let all = Containers::decode(&bytes, support::chests::items()).map_err(|e| anyhow!(e))?;
    let slots = all.get(at).context("chest")?.keyed();
    Ok(slots.iter().flatten().map(|(_, n)| n).sum())
}

/// 车上发、车上收、站台收、站台发，各有几件。
async fn all(me: &Me, car: &VehicleView) -> Result<[u32; 4]> {
    let core = car.core.context("core")?;
    let pouch = |d| {
        let c = at(core, d);
        let p = pocket(SpaceKey(car.key), BlockPos::new(c[0], c[1], c[2]));
        [p.x, p.y, p.z]
    };
    Ok([
        inside(me, pouch(OUT)).await?,
        inside(me, pouch(IN)).await?,
        inside(me, at(CORE, SHED_IN)).await?,
        inside(me, at(CORE, SHED_OUT)).await?,
    ])
}

#[tokio::test]
async fn a_truck_loads_and_unloads_until_it_drives_away() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut me = Me::join(&dir, &id, 1).await?;
    me.ticks(20)?;
    assert_eq!(inside(&me, at(CORE, SHED_OUT)).await?, 300, "还没出发");
    me.send(0, 0, CORE).await?;
    let car = me.look(None).await?.vehicles[0].clone();
    me.drive(&car, 0.0, 80).await?;
    let gauge = me.look(None).await?.gauge;
    assert!(gauge.loads && gauge.unloads && !gauge.plugged, "{gauge:?}");
    let [out, got, unloaded, left] = all(&me, &car).await?;
    assert_eq!((out, unloaded), (0, 40), "没有卸完");
    assert!(got > 0 && left > 0, "正装到一半：{got} {left}");
    assert_eq!(got + left, 300);

    crash(me.up).await;
    let mut me = Me::join(&dir, &id, 1000).await?;
    me.ticks(2)?;
    let car = me.look(None).await?.vehicles[0].clone();
    let [out, more, unloaded, less] = all(&me, &car).await?;
    assert_eq!((out, unloaded, more + less), (0, 40, 300));
    assert!(more >= got, "装上的货没了：{got} {more}");

    // 重新坐上去开走，不再装。
    me.send(1, car.key, [0; 3]).await?;
    me.drive(&car, 1.0, 60).await?;
    let away = all(&me, &car).await?;
    assert!(away[1] < 300, "开走前就装完了");
    me.drive(&car, 0.0, 40).await?;
    assert_eq!(all(&me, &car).await?, away);
    assert_eq!(me.look(None).await?.gauge, Default::default(), "开走就断开");
    assert_eq!(away[1] + away[3], 300);
    me.up.handle.abort();
    Ok(())
}
