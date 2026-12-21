//! 调度分区南侧：程序盘刻录、复制和异机载入，读档后再用箱内副本恢复模块。

use super::{side, Y};
use crate::ctx::{goto, put, settle};
use mw_items::{ItemStack, PlayerInv};
use mw_play::{Mode, Survival, VoxelGame, PROGRAM_KEY};
use mw_world::BlockRegistry;

const PROGRAM: [&str; 4] = [
    "route:kits:1",
    "route:add:receive:iron_dust:7",
    "route:add:supply:*:2",
    "route:add:desk",
];

pub(super) fn build(game: &mut VoxelGame) -> Result<String, String> {
    let (source, dest, chest) = (side(1, 5), side(3, 5), side(5, 5));
    goto(game, source)?;
    let node = game
        .registry()
        .lookup("base:route_node")
        .ok_or("缺调度节点")?;
    let box_id = game.registry().lookup("base:chest").ok_or("缺箱子")?;
    put(game, source, node)?;
    put(game, dest, node)?;
    put(game, chest, box_id)?;
    settle(game, 5);
    for line in PROGRAM {
        game.configure_pipe(source, line)?;
    }
    let items = game.shared_catalog().0;
    let disk = items.id("dispatch_disk").ok_or("缺程序盘")?;
    let mut inv = PlayerInv::new();
    inv.inv.set(0, Some(ItemStack::new(disk, 2)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    game.configure_held(&mut s, source, "disk:write")?;
    game.configure_held(&mut s, source, "disk:copy:1")?;
    let original = s.inv.held().ok_or("原盘丢失")?;
    let copy = s.inv.inv.get(1).ok_or("副本丢失")?;
    if copy != original || copy.count != 1 || items.entry(copy, PROGRAM_KEY).is_none() {
        return Err("程序盘原件和副本不符".into());
    }
    s.inv.select(1);
    game.configure_held(&mut s, dest, "disk:load")?;
    if game.pipe_config(dest) != PROGRAM {
        return Err("副本未完整载入".into());
    }
    let c = game.chest_at(chest).ok_or("找不到程序盘箱")?;
    for i in 0..2 {
        let stack = s.inv.inv.take_from(i, 1).ok_or("程序盘少件")?;
        if c.write()
            .map_err(|_| "程序盘箱被占用")?
            .set_slot(i, Some(stack))
            .is_some()
        {
            return Err("程序盘放不进箱子".into());
        }
    }
    Ok(format!(
        "ok 程序盘：两张盘各含 1 个扩位件与 3 个模块，副本载入成功，存于箱子 ({},{Y},5)",
        chest.x
    ))
}

pub(super) fn verify(game: &mut VoxelGame) -> Result<String, String> {
    let (dest, chest) = (side(3, 5), side(5, 5));
    goto(game, dest)?;
    settle(game, 5);
    if game.pipe_config(dest) != PROGRAM {
        return Err("读档后调度程序不符".into());
    }
    let c = game.chest_at(chest).ok_or("读档后找不到程序盘箱")?;
    let mut inv = PlayerInv::new();
    {
        let mut c = c.write().map_err(|_| "程序盘箱被占用")?;
        inv.inv.set(0, c.slots()[1]);
        c.set_slot(1, None);
    }
    let items = game.shared_catalog().0;
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    game.configure_pipe(dest, "route:clear")?;
    game.configure_held(&mut s, dest, "disk:load")?;
    c.write()
        .map_err(|_| "程序盘箱被占用")?
        .set_slot(1, s.inv.inv.take_from(0, 1));
    if game.pipe_config(dest) != PROGRAM {
        return Err("读档后程序盘恢复失败".into());
    }
    Ok("ok 读档后从箱中取出副本，清空目标节点并恢复全部模块".into())
}
