//! 让样板厂区运转起来：定管道方向、往供料柜放料、推进一段时间，再看成品柜里有没有货。
//!
//! 数据和造型写在同一份文件里：`> 起点 终点` 是一段管往哪边流，`* 坐标 物品 件数` 是开工前放的料，
//! `% 坐标 流体 毫升` 是开工前灌的罐，`! 坐标` 是收成品的柜子，`~ 坐标 航线号` 给港口调度台设航线。没有 `!` 的厂区只是造型，不跑。

use crate::ctx;
use mw_play::{ChestStack, VoxelGame};
use mw_world::BlockPos;
use mw_worldgen::FLAT_SURFACE;

/// 从头道工序做到第一批成品要走多久，毫秒；留了一倍余量。
const WARM_MS: u64 = 480_000;
/// 等货船时每隔这么久看一眼。
const GLANCE_MS: u64 = 1_000;
const CHUNK: i32 = 16;

/// 厂区的供料、流向和成品柜。
#[derive(Default)]
pub(crate) struct Flow<'a> {
    arrows: Vec<(BlockPos, BlockPos)>,
    goods: Vec<(BlockPos, &'a str, u32)>,
    fluids: Vec<(BlockPos, &'a str, u32)>,
    product: Option<BlockPos>,
    routes: Vec<(BlockPos, u16)>,
    /// 厂房里的设备，用来算在生产的范围。
    pub(crate) machines: Vec<BlockPos>,
    /// 各栋厂房的终端，没出货时用来说清卡在哪。
    pub(crate) terminals: Vec<BlockPos>,
}

fn cell(n: &[i32]) -> Option<BlockPos> {
    let &[x, y, z] = n else {
        return None;
    };
    Some(BlockPos::new(x, y + FLAT_SURFACE as i32, z))
}

impl<'a> Flow<'a> {
    /// 收下一行；不归这里管的返回 `false`。
    pub(crate) fn take(&mut self, line: &'a str) -> Result<bool, String> {
        let bad = || format!("看不懂的一行：{line}");
        let words: Vec<&str> = line.split(' ').collect();
        let numbers = |from: usize, to: usize| -> Option<Vec<i32>> {
            words
                .get(from..to)?
                .iter()
                .map(|v| v.parse().ok())
                .collect()
        };
        let at = |from: usize| cell(&numbers(from, from + 3)?);
        match words[0] {
            ">" => {
                let pair = at(1).zip(at(4)).ok_or_else(bad)?;
                self.arrows.push(pair);
            }
            "*" | "%" => {
                let count = words.get(5).and_then(|v| v.parse().ok());
                let (at, count) = at(1).zip(count).ok_or_else(bad)?;
                let list = match words[0] {
                    "%" => &mut self.fluids,
                    _ => &mut self.goods,
                };
                list.push((at, words[4], count));
            }
            "~" => {
                let route = words.get(4).and_then(|v| v.parse().ok());
                self.routes.push(at(1).zip(route).ok_or_else(bad)?);
            }
            "!" => self.product = Some(at(1).ok_or_else(bad)?),
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// 成品柜里一共有多少件；不分是哪种车。
    fn made(&self, game: &mut VoxelGame, at: BlockPos) -> Result<u32, String> {
        let shelf = game.chest_at(at).ok_or("成品柜没搭好")?;
        let shelf = shelf.read().map_err(|_| "成品柜被占用")?;
        Ok(shelf.total())
    }

    /// 供料柜、管道、设备和成品柜围出的范围，也就是在生产的那片，两角。
    fn corners(&self) -> ([i32; 2], [i32; 2]) {
        let tanks = self.fluids.iter().map(|f| f.0);
        let shelves = self
            .goods
            .iter()
            .map(|g| g.0)
            .chain(tanks)
            .chain(self.product);
        let pipes = self.arrows.iter().flat_map(|a| [a.0, a.1]);
        let all: Vec<_> = shelves
            .chain(pipes)
            .chain(self.machines.iter().copied())
            .map(|p| [p.x, p.z])
            .collect();
        let edge = |i: usize| all.iter().map(move |p| p[i]);
        let low = [0, 1].map(|i| edge(i).min().unwrap_or(0));
        (low, [0, 1].map(|i| edge(i).max().unwrap_or(0)))
    }

    /// 推进到有成品，返回件数。
    fn warm_up(&self, game: &mut VoxelGame, product: BlockPos) -> Result<u32, String> {
        if self.routes.is_empty() {
            ctx::advance_ms(game, WARM_MS);
            return self.made(game, product);
        }
        Ok(first_return(game))
    }

    /// 站到正中，把在生产的那片全部载入，再开工。返回做出多少件成品，只是造型的厂区返回 `None`。
    pub(crate) fn start(&self, game: &mut VoxelGame) -> Result<Option<u32>, String> {
        let Some(product) = self.product else {
            return Ok(None);
        };
        let (low, high) = self.corners();
        let ground = FLAT_SURFACE as i32;
        let half = [0, 1].map(|i| (high[i] - low[i]) / 2);
        // 载入范围是圆的，要够到角上。
        let reach = f64::from(half[0]).hypot(f64::from(half[1])) as i32 / CHUNK + 2;
        let view = game.view_distance();
        game.set_view_distance(view.max(reach), 1);
        game.set_vertical_view(2);
        let middle = BlockPos::new(low[0] + half[0], ground + 30, low[1] + half[1]);
        ctx::goto(game, middle)?;
        for x in (low[0]..high[0]).step_by(CHUNK as usize).chain([high[0]]) {
            for z in (low[1]..high[1]).step_by(CHUNK as usize).chain([high[1]]) {
                ctx::wait_loaded(game, BlockPos::new(x, ground + 1, z))?;
            }
        }
        ctx::settle(game, 60);
        for &(from, to) in &self.arrows {
            if !game.set_arrow(from, to) {
                return Err(format!("管道 {from:?} 定不了方向"));
            }
        }
        for &(at, key, n) in &self.goods {
            let id = game.items().id(key).ok_or(format!("缺少物品 {key}"))?;
            let shelf = game.chest_at(at).ok_or(format!("{key} 柜没搭好"))?;
            let put = shelf
                .write()
                .map_err(|_| "柜子被占用")?
                .give(ChestStack::new(id, n));
            if put != n {
                return Err(format!("{key} 只放进 {put} 件"));
            }
        }
        for &(at, key, ml) in &self.fluids {
            fill(game, at, key, ml)?;
        }
        for &(at, route) in &self.routes {
            if !game.set_dock_route(at, route) {
                return Err(format!("{at:?} 不是调度台"));
            }
        }
        let made = self.warm_up(game, product)?;
        if made == 0 {
            let pages = self.terminals.iter().map(|&at| game.site_page_at(at));
            let docks = self.routes.iter().map(|&(at, _)| game.site_page_at(at));
            let pages: Vec<_> = pages.chain(docks).map(|p| format!("{p:?}")).collect();
            return Err(format!("厂区开工后没有产出成品：\n{}", pages.join("\n")));
        }
        game.set_view_distance(view, 1);
        Ok(Some(made))
    }
}

/// 往罐里灌满说好的量。
pub(crate) fn fill(game: &mut VoxelGame, at: BlockPos, key: &str, ml: u32) -> Result<(), String> {
    let ind = game.industry().ok_or("工业未装配")?;
    let fluid = ind.shop.fluid_id(key).ok_or(format!("缺少流体 {key}"))?;
    let tank = game.tank_at(at).ok_or(format!("{key} 罐没搭好"))?;
    let mut tank = tank.write().map_err(|_| "罐被占用")?;
    let filled = tank.fill(fluid, ml).map_err(|e| format!("{e:?}"))?;
    if filled != ml {
        return Err(format!("{key} 只灌进 {filled} 毫升"));
    }
    Ok(())
}

/// 推进到货船从对岸装着货开回来、走了一半，返回船上的箱数；货要在对岸卸下、进过柜才装得回来。
fn first_return(game: &mut VoxelGame) -> u32 {
    let mut home = None;
    for _ in 0..WARM_MS / GLANCE_MS {
        ctx::advance_ms(game, GLANCE_MS);
        let ships = game.ships();
        let Some(ship) = ships.first() else {
            continue;
        };
        let away = *home.get_or_insert(ship.from) != ship.from;
        if away && ship.sailing && ship.left_ms < ship.total_ms / 2 {
            return ship.boxes;
        }
    }
    0
}
