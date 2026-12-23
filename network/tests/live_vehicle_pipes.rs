//! 联机时载具上的箱子、管子和漏斗自己搬东西：出发、崩溃重开、停车和挖断都不多不少。

use anyhow::{anyhow, Context, Result};
use mw_fleet::{pocket, SpaceKey};
use mw_mod_containers::{commit, Containers, ContainersStage, Write};
use mw_network::{authority::VehicleView, identity::Identity, Mode};
use mw_runtime::action::ResKey;
use mw_session::OpId;
use mw_world::BlockPos;
use std::path::Path;

mod garage;
#[allow(dead_code)]
mod support;
use garage::{blocks_with_machines, held, write_save, Me, CORE, FLOOR};
use support::death::crash;

/// 坐标相对核心。左边一条管线从前往后送，右边漏斗从上面的箱子往前送。
const FROM: [i32; 3] = [-1, 0, -3];
const PIPES: [[i32; 3]; 3] = [[-1, 0, -2], [-1, 0, -1], [-1, 0, 0]];
const TO: [i32; 3] = [-1, 0, 1];
const TOP: [i32; 3] = [1, 1, -1];
const HOPPER: [i32; 3] = [1, 0, -1];
const LOW: [i32; 3] = [1, 0, -2];

fn at(core: [i32; 3], d: [i32; 3]) -> [i32; 3] {
    [0, 1, 2].map(|i| core[i] + d[i])
}

fn pouch(key: u32, c: [i32; 3]) -> [i32; 3] {
    let p = pocket(SpaceKey(key), BlockPos::new(c[0], c[1], c[2]));
    [p.x, p.y, p.z]
}

/// 小车上装好箱子、管子和漏斗，两只箱子里先放着圆石。
fn save(dir: &Path, piped: u32, hopped: u32) -> Result<()> {
    let mut boxes = Containers::new(support::chests::items());
    let mut stage = ContainersStage::default();
    for (d, slots, n) in [
        (FROM, 27, piped),
        (TO, 27, 0),
        (TOP, 27, hopped),
        (HOPPER, 5, 0),
        (LOW, 27, 0),
    ] {
        let mut all = vec![None; slots];
        for (i, slot) in all.iter_mut().enumerate() {
            let left = n.saturating_sub(i as u32 * 40).min(40);
            *slot = (left > 0).then(|| (ResKey::plain("cobble"), left));
        }
        stage.put(at(CORE, d), Write::Image(all));
    }
    commit(&mut boxes, stage, 0);
    let bytes = boxes.encode().map_err(|e| anyhow!("{e:?}"))?;
    let put = |d, name| {
        let [x, y, z] = at(CORE, d);
        (BlockPos::new(x, y, z), name)
    };
    let mut extra: Vec<_> = PIPES.iter().map(|d| put(*d, "base:pipe_t0")).collect();
    extra.extend([FROM, TO, TOP, LOW].map(|d| put(d, "base:chest")));
    extra.push(put(HOPPER, "base:hopper"));
    let spawn = [12, i64::from(FLOOR), 9];
    write_save(dir, &blocks_with_machines()?, spawn, &extra, Some(bytes))
}

/// 箱子里共有几件；没有箱子时是 `None`。
async fn inside(me: &Me, at: [i32; 3]) -> Result<Option<u32>> {
    let (_, snap) = me.up.client.fetch_container(Mode::Tcp, at).await?;
    let Some(bytes) = snap.data else {
        return Ok(None);
    };
    let all = Containers::decode(&bytes, support::chests::items()).map_err(|e| anyhow!(e))?;
    let slots = all.get(at).context("chest")?.keyed();
    Ok(Some(slots.iter().flatten().map(|(_, n)| n).sum()))
}

/// 车上这几格箱子里各有几件。
async fn aboard<const N: usize>(
    me: &Me,
    car: &VehicleView,
    cells: [[i32; 3]; N],
) -> Result<[u32; N]> {
    let core = car.core.context("core")?;
    let mut out = [0; N];
    for (n, d) in out.iter_mut().zip(cells) {
        let spot = pouch(car.key, at(core, d));
        *n = inside(me, spot)
            .await?
            .with_context(|| format!("{d:?} 没有箱子"))?;
    }
    Ok(out)
}

/// 地上一共有几块圆石。
async fn on_ground(me: &Me, op: u64) -> Result<u32> {
    let blocks = blocks_with_machines()?;
    let mut n = 0;
    for (i, pos) in (0..).zip(garage::chunks()) {
        let op = OpId(op + i);
        let c = &me.up.client;
        let (_, _, view) = c
            .fetch_scene(Mode::Tcp, op, pos, None, &blocks, None)
            .await?;
        let mine = view.drops().filter(|d| d.item.ends_with("cobble"));
        n += mine.map(|d| d.count).sum::<u32>();
    }
    Ok(n)
}

#[tokio::test]
async fn pipes_and_hoppers_keep_moving_goods_aboard() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    save(&dir, 40, 12)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut me = Me::join(&dir, &id, 1).await?;
    // 在地上先送一会儿，管里有货时出发。
    me.ticks(12)?;
    let early = inside(&me, at(CORE, FROM)).await?.context("箱子")?;
    assert!(early < 40, "地上没开始送");
    me.send(0, 0, CORE).await?;
    let car = me.look(None).await?.vehicles[0].clone();
    me.drive(&car, 1.0, 70).await?;
    let [from, to, top, low] = aboard(&me, &car, [FROM, TO, TOP, LOW]).await?;
    assert!(from < early && to > 0, "车上的管子没送：{from} {to}");
    assert!(from + to <= 40 && top + low <= 12);
    assert!(low > 0, "车上的漏斗没送：{top} {low}");
    me.drive(&car, 0.0, 20).await?;

    crash(me.up).await;
    let mut me = Me::join(&dir, &id, 1000).await?;
    me.ticks(2)?;
    let car = me.look(None).await?.vehicles[0].clone();
    let [from, to] = aboard(&me, &car, [FROM, TO]).await?;
    assert!(from + to <= 40, "多出来了：{from} {to}");
    me.drive(&car, 0.0, 340).await?;
    let done = aboard(&me, &car, [FROM, TO, TOP, HOPPER, LOW]).await?;
    assert_eq!(done, [0, 40, 0, 0, 12]);
    me.up.handle.abort();
    Ok(())
}

#[tokio::test]
async fn goods_in_the_pipe_come_back_when_it_is_dug_or_parked() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    save(&dir, 90, 0)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut me = Me::join(&dir, &id, 1).await?;
    me.ticks(2)?;
    me.send(0, 0, CORE).await?;
    let car = me.look(None).await?.vehicles[0].clone();
    let core = car.core.context("core")?;
    me.drive(&car, 0.0, 30).await?;

    // 挖断中间一格：管里的货掉在脚边或回到箱子，断开以后不再送。
    if me.edit(car.key, at(core, PIPES[1]), 0, None).await.is_err() {
        panic!("改不了：{:?}", me.look(None).await?.told);
    }
    me.drive(&car, 0.0, 10).await?;
    let [from, to] = aboard(&me, &car, [FROM, TO]).await?;
    let loose = held(&me, "cobble").await? + on_ground(&me, 1000).await?;
    assert_eq!(from + to + loose, 90, "{from} {to} {loose}");
    crash(me.up).await;
    let mut me = Me::join(&dir, &id, 2000).await?;
    me.ticks(2)?;
    let car = me.look(None).await?.vehicles[0].clone();
    let now = aboard(&me, &car, [FROM, TO]).await?;
    assert_eq!(now, [from, to]);
    let again = held(&me, "cobble").await? + on_ground(&me, 3000).await?;
    assert_eq!(again, loose);

    // 接回去接着送，送到一半停车。
    let under = at(core, [PIPES[1][0], -1, PIPES[1][2]]);
    me.drive(&car, 0.0, 2).await?;
    me.give("pipe", 1).await?;
    let pipe = garage::slot_of(&me, "pipe").await?;
    if me.edit(car.key, under, 2, Some((pipe, 0))).await.is_err() {
        panic!("改不了：{:?}", me.look(None).await?.told);
    }
    // 重开后世界时钟要先追上工厂。
    me.drive(&car, 0.0, 180).await?;
    let [less, more] = aboard(&me, &car, [FROM, TO]).await?;
    assert!(less < from && more > to, "接回去没接着送：{less} {more}");
    let pose = me.look(None).await?.vehicles[0].pose;
    let guess = |d| pose.point_out(at(core, d).map(|v| f64::from(v) + 0.5));
    let (a, b) = (guess(FROM), guess(TO));
    me.send(3, car.key, [0; 3]).await?;
    assert!(me.look(None).await?.vehicles.is_empty());
    me.ticks(500)?;
    let mut found = Vec::new();
    for near in [a, b] {
        let near = near.map(|v| v.floor() as i32);
        let mut here = None;
        for n in 0..27 {
            let step = [n % 3 - 1, n / 9 - 1, n / 3 % 3 - 1];
            here = here.or(inside(&me, at(near, step)).await?);
        }
        found.push(here.context("箱子没落地")?);
    }
    assert_eq!(found, [0, 90 - loose], "停车后没送完");
    me.up.handle.abort();
    Ok(())
}
