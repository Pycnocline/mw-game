//! 南侧独立管线。绑定后从十格外下单，读档后再用箱内请求器取货。

use super::{count, item, side};
use crate::ctx::{advance_ms, goto, put, settle, wait_loaded};
use mw_items::{ItemStack, PlayerInv};
use mw_play::{Mode, Survival, VoxelGame, BIND_KEY};
use mw_world::{BlockPos, BlockRegistry};

const KEY: &str = "copper_dust";

fn at(dx: i32) -> BlockPos {
    side(dx, 10)
}

pub(super) fn build(game: &mut VoxelGame) -> Result<String, String> {
    goto(game, at(5))?;
    wait_loaded(game, at(8))?;
    for (i, key) in [
        "chest",
        "route_node",
        "pipe_t0",
        "pipe_t0",
        "pipe_t0",
        "route_desk_block",
        "chest",
    ]
    .into_iter()
    .enumerate()
    .chain([(8, "chest")])
    {
        let id = game
            .registry()
            .lookup(&format!("base:{key}"))
            .ok_or(format!("缺方块 {key}"))?;
        put(game, at(i as i32), id)?;
    }
    settle(game, 5);
    game.configure_pipe(at(1), "route:add:supply:copper_dust:2")?;
    let stock = ItemStack::new(item(game, KEY)?, 10);
    game.chest_at(at(0))
        .ok_or("缺供货箱")?
        .write()
        .map_err(|_| "供货箱被占用")?
        .give(stock);

    let items = game.shared_catalog().0;
    let remote = items.id("route_remote_orderer").ok_or("缺请求器")?;
    let mut inv = PlayerInv::new();
    inv.inv.set(0, Some(ItemStack::new(remote, 2)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    game.configure_held(&mut s, at(5), "remote:bind")?;
    let bound = s.inv.held().ok_or("请求器丢失")?;
    let blank = s.inv.inv.get(1).ok_or("备用请求器丢失")?;
    if bound.count != 1
        || items.entry(bound, BIND_KEY).is_none()
        || blank != ItemStack::new(remote, 1)
    {
        return Err("绑定没有只改一件请求器".into());
    }
    let c = game.chest_at(at(8)).ok_or("缺请求器箱")?;
    for i in 0..2 {
        c.write()
            .map_err(|_| "请求器箱被占用")?
            .set_slot(i, s.inv.inv.take_from(i, 1));
    }
    order(game, 4)?;
    Ok(format!(
        "ok 手持请求器：十格外下单送达 4 件，已绑定与备用请求器各一件，存于箱子 {:?}",
        at(8)
    ))
}

fn order(game: &mut VoxelGame, expected: u32) -> Result<(), String> {
    goto(game, at(5))?;
    wait_loaded(game, at(8))?;
    settle(game, 5);
    let c = game.chest_at(at(8)).ok_or("找不到请求器箱")?;
    let mut inv = PlayerInv::new();
    {
        let mut c = c.write().map_err(|_| "请求器箱被占用")?;
        inv.inv.set(0, c.slots()[0]);
        c.set_slot(0, None);
    }
    let items = game.shared_catalog().0;
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    goto(game, at(15))?;
    game.configure_held(&mut s, at(5), "remote:order:copper_dust:4")?;
    c.write()
        .map_err(|_| "请求器箱被占用")?
        .set_slot(0, s.inv.inv.take_from(0, 1));
    advance_ms(game, 12_000);
    let received = count(game, at(6), KEY)?;
    let stock = count(game, at(0), KEY)?;
    if received != expected || stock + received != 10 {
        return Err(format!(
            "请求器下单应送达 {expected} 件，实收 {received} 件，仓库剩 {stock} 件"
        ));
    }
    Ok(())
}

pub(super) fn verify(game: &mut VoxelGame) -> Result<String, String> {
    order(game, 8)?;
    Ok("ok 读档后再次手持下单，累计送达 8 件，仓库保留 2 件".into())
}
