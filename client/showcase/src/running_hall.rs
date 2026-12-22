//! 会运转的样板厂房：各厂只给一份 [`Sample`] 数据（外壳、设备、管线、备料、成品），搭建、备料与核对都在这里。
//!
//! 供料放在厂外的抽屉柜和水罐里，成品进厂外的抽屉柜。读档后成品继续变多才算通过。

use crate::ctx::{advance_ms, goto, put, revive, settle, wait_loaded};
use crate::plants::{block, off};
use crate::ZoneReport;
use mw_play::{ChestStack, VoxelGame};
use mw_world::BlockPos;

/// 相对厂房西北下角的一格。
pub type Cell = [i32; 3];

/// 一座样板厂房。坐标都相对 `origin`。
pub struct Sample {
    /// 标识，也是样板存档名去掉 `campus-` 的部分。
    pub id: &'static str,
    /// 叫什么，用在报告里。
    pub name: &'static str,
    /// 分区的说明牌。
    pub title: &'static str,
    /// 外壳的西北下角；这一层是地板，与地面齐平。
    pub origin: BlockPos,
    /// 外壳最后一格。
    pub last: Cell,
    /// 外壳上某一格用什么方块。
    pub shell: fn(Cell) -> &'static str,
    /// 设备、墙上的口、厂外的管线和电源。
    pub parts: &'static [(Cell, &'static str)],
    /// 墙外的造型，依次铺满的长方体（两个对角，含）；不参与生产。
    pub yard: &'static [(Cell, Cell, &'static str)],
    /// 两头都能进出货的管线，用箭头定下往哪边流。
    pub arrows: &'static [(Cell, Cell)],
    /// 开工前往哪个柜子放什么、放多少件。
    pub goods: &'static [(Cell, &'static str, u32)],
    /// 开工前往哪个罐灌什么、灌多少毫升。
    pub fluids: &'static [(Cell, &'static str, u32)],
    /// 收成品的柜子与成品。
    pub product: (Cell, &'static str),
    /// 终端。
    pub terminal: Cell,
    /// 搭好后推进多久应当已经出货，毫秒。
    pub warm_ms: u64,
    /// 机位：名称、眼睛坐标、偏航、俯仰、时刻。
    pub views: &'static str,
}

/// 全部样板厂房。
pub const ALL: [&Sample; 6] = [
    &crate::chip_hall::SAMPLE,
    &crate::pack_hall::SAMPLE,
    &crate::steel_hall::SAMPLE,
    &crate::works_hall::SAMPLE,
    &crate::refinery_hall::SAMPLE,
    &crate::battery_hall::SAMPLE,
];

fn item(game: &VoxelGame, key: &str) -> Result<mw_items::ItemId, String> {
    game.items().id(key).ok_or(format!("缺少物品 {key}"))
}

impl Sample {
    fn at(&self, cell: Cell) -> BlockPos {
        off(self.origin, cell)
    }

    fn center(&self) -> BlockPos {
        self.at([self.last[0] / 2, 1, self.last[2] / 2])
    }

    /// 站到厂房正中，把视距放到装得下整座厂房；返回原来的视距。
    fn enter(&self, game: &mut VoxelGame) -> Result<i32, String> {
        let old = game.view_distance();
        // 从正中到最远一格有多少个区块，墙外的造型也算上。
        let ends = self.yard.iter().flat_map(|&(a, b, _)| [a, b]);
        let far = |c: Cell| [0, 2].map(|i| (c[i] - self.last[i] / 2).abs());
        let reach = ends.chain([self.last]).flat_map(far).max();
        let half = reach.unwrap_or(0) / 16;
        game.set_view_distance(old.max(half + 2), 1);
        goto(game, self.at(self.last.map(|v| v / 2)))?;
        Ok(old)
    }

    fn assemble(&self, game: &mut VoxelGame) -> Result<(), String> {
        for x in 0..=self.last[0] {
            for y in 0..=self.last[1] {
                for z in 0..=self.last[2] {
                    let at = [x, y, z];
                    if (0..3).any(|i| at[i] == 0 || at[i] == self.last[i]) {
                        let id = block(game, (self.shell)(at))?;
                        put(game, self.at(at), id)?;
                    }
                }
            }
        }
        for &(at, name) in self.parts {
            let id = block(game, name)?;
            put(game, self.at(at), id)?;
        }
        for &(from, to, name) in self.yard {
            let id = block(game, name)?;
            for x in from[0]..=to[0] {
                for y in from[1]..=to[1] {
                    for z in from[2]..=to[2] {
                        put(game, self.at([x, y, z]), id)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// 装满供料的柜子和罐。
    fn stock(&self, game: &mut VoxelGame) -> Result<(), String> {
        for &(at, key, n) in self.goods {
            let goods = ChestStack::new(item(game, key)?, n);
            let shelf = game.chest_at(self.at(at));
            let shelf = shelf.ok_or(format!("{key} 柜没搭好"))?;
            let put = shelf.write().map_err(|_| "柜子被占用")?.give(goods);
            if put != n {
                return Err(format!("{key} 只放进 {put} 件"));
            }
        }
        for &(at, key, ml) in self.fluids {
            let ind = game.industry().ok_or("工业未装配")?;
            let fluid = ind.shop.fluid_id(key).ok_or(format!("缺少流体 {key}"))?;
            let tank = game.tank_at(self.at(at)).ok_or(format!("{key} 罐没搭好"))?;
            let mut tank = tank.write().map_err(|_| "罐被占用")?;
            let filled = tank.fill(fluid, ml).map_err(|e| format!("{e:?}"))?;
            if filled != ml {
                return Err(format!("{key} 只灌进 {filled} 毫升"));
            }
        }
        Ok(())
    }

    /// 等整座厂房和墙外的柜、罐、电源所在的区块都载入。只等正中的话，机器慢时厂房还缺着角，读档后不开工。
    fn wait_whole(&self, game: &mut VoxelGame) -> Result<(), String> {
        const CHUNK: usize = mw_world::CHUNK_SIZE as usize;
        let steps = |axis: usize| (0..self.last[axis]).step_by(CHUNK).chain([self.last[axis]]);
        for x in steps(0) {
            for y in steps(1) {
                for z in steps(2) {
                    wait_loaded(game, self.at([x, y, z]))?;
                }
            }
        }
        for &(at, _) in self.parts {
            wait_loaded(game, self.at(at))?;
        }
        Ok(())
    }

    /// 把供料补到开头那么多；罐和柜里剩着的不动。
    fn refill(&self, game: &mut VoxelGame) -> Result<(), String> {
        for &(at, key, n) in self.goods {
            let goods = item(game, key)?;
            let shelf = game.chest_at(self.at(at));
            let shelf = shelf.ok_or(format!("{key} 柜不见了"))?;
            let mut shelf = shelf.write().map_err(|_| "柜子被占用")?;
            let gap = n.saturating_sub(shelf.count_of(goods.0));
            if gap > 0 {
                shelf.give(ChestStack::new(goods, gap));
            }
        }
        for &(at, key, ml) in self.fluids {
            let ind = game.industry().ok_or("工业未装配")?;
            let fluid = ind.shop.fluid_id(key).ok_or(format!("缺少流体 {key}"))?;
            let tank = game.tank_at(self.at(at)).ok_or(format!("{key} 罐不见了"))?;
            let mut tank = tank.write().map_err(|_| "罐被占用")?;
            let gap = ml.saturating_sub(tank.amount());
            tank.fill(fluid, gap).map_err(|e| format!("{e:?}"))?;
        }
        Ok(())
    }

    /// 成品柜里有多少件。
    fn made(&self, game: &mut VoxelGame) -> Result<u32, String> {
        let product = item(game, self.product.1)?;
        let shelf = game.chest_at(self.at(self.product.0));
        let shelf = shelf.ok_or("成品柜不见了")?;
        let shelf = shelf.read().map_err(|_| "成品柜被占用")?;
        Ok(shelf.count_of(product.0))
    }

    /// 搬空成品，返回搬走多少件。
    fn take_all(&self, game: &mut VoxelGame) -> Result<u32, String> {
        let n = self.made(game)?;
        let product = item(game, self.product.1)?;
        let shelf = game.chest_at(self.at(self.product.0));
        let shelf = shelf.ok_or("成品柜不见了")?;
        let mut shelf = shelf.write().map_err(|_| "成品柜被占用")?;
        Ok(shelf.take(n, &|id| id == product.0).map_or(0, |s| s.count))
    }

    /// 搭好厂房，备料，推进到出成品。
    pub fn build(&self, game: &mut VoxelGame) -> Result<ZoneReport, String> {
        let center = self.center();
        revive(game);
        let view = self.enter(game)?;
        self.assemble(game)?;
        settle(game, 5);
        for &(from, to) in self.arrows {
            if !game.set_arrow(self.at(from), self.at(to)) {
                return Err(format!("管道 {from:?} 定不了方向"));
            }
        }
        self.stock(game)?;
        advance_ms(game, self.warm_ms);
        let line = match self.made(game)? {
            0 => {
                let page = game.site_page_at(self.at(self.terminal));
                format!("FAIL {}没有产出成品：{page:?}", self.name)
            }
            n => format!("ok {}产出 {n} 件成品", self.name),
        };
        game.set_view_distance(view, 1);
        Ok(ZoneReport {
            id: self.id.into(),
            center: [center.x, center.y, center.z],
            title: self.title.into(),
            lines: vec![line],
        })
    }

    /// 读档后接着推进，还要继续出成品。
    pub fn verify(&self, game: &mut VoxelGame) -> Result<Vec<String>, String> {
        let view = self.enter(game)?;
        self.wait_whole(game)?;
        settle(game, 30);
        // 世界搭得久，料可能早就用完、柜子可能早就满了：补料、搬空，再看还出不出货。
        self.refill(game)?;
        let kept = self.take_all(game)?;
        // 流水线可能已经走空，要从头道工序重新走一遍。
        advance_ms(game, self.warm_ms);
        let made = self.made(game)?;
        game.set_view_distance(view, 1);
        let mark = if kept > 0 && made > 0 { "ok" } else { "FAIL" };
        Ok(vec![format!(
            "{mark} 读档后{}成品柜留有 {kept} 件，搬空后又产出 {made} 件",
            self.name
        )])
    }
}

/// 依次搭好全部样板厂房。
pub fn build_all(game: &mut VoxelGame) -> Result<Vec<ZoneReport>, String> {
    ALL.iter().map(|s| s.build(game)).collect()
}

/// 逐座核对；`reports` 是 [`build_all`] 的结果。
pub fn verify_all(game: &mut VoxelGame, reports: &mut [ZoneReport]) -> Result<(), String> {
    for (sample, report) in ALL.iter().zip(reports) {
        report.lines.extend(sample.verify(game)?);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 搭出来就能成形、达标、出货，路上也真有车；搬空成品后还会接着出。
    #[test]
    fn every_sample_runs_and_carts_are_on_the_move() {
        for sample in ALL {
            let name = format!("mw-hall-{}-{}", sample.id, std::process::id());
            let dir = std::env::temp_dir().join(name);
            let mut game = crate::campus::open(&dir).unwrap();
            let report = sample.build(&mut game).unwrap();
            assert!(!report.failed(), "{report:?}");
            let mut most = 0;
            for _ in 0..20 {
                advance_ms(&mut game, 500);
                most = most.max(game.carts().len());
            }
            assert!(most > 0, "{report:?}");
            let lines = sample.verify(&mut game).unwrap();
            assert!(lines.iter().all(|l| l.starts_with("ok")), "{lines:?}");
            drop(game);
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }
}
