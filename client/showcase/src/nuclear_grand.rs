//! 核电站样板里的大设备：两座池式大堆芯，各推动一套整机汽轮机组，电存进机组旁的储能阵列。
//!
//! 位置都从方块数据里认控制器得来，管道的方向由 `nuclear_loop` 定；这里装燃料、装水、核对。
//! 三分钟的实测：管道跑满后每套机组每秒往阵列里存 13,000 到 14,000 单位，上限是 14,400。

use crate::ctx::{advance_ms, goto, settle, wait_loaded};
use crate::nuclear::{count_line, CENTER};
use crate::nuclear_desk;
use crate::nuclear_fuel;
use crate::nuclear_loop::{self, fed, fill_tank};
use crate::nuclear_store;
use crate::nuclear_warm;
use crate::plants::off;
use mw_play::VoxelGame;
use mw_world::BlockPos;

const POOL: &str = "pool_core_controller_t6";
const TURBINE: &str = "grand_turbine_controller_t6";
const TANK: &str = "mass_tank_t3";
const ARRAY: &str = "storage_array_controller";
/// 储能阵列紧挨控制器的能量口，几个口共用一份存量。
const STORE_PORT: [i32; 3] = [0, 0, -1];
/// 厂区里各有几个，数据改动后对不上就说明造型脚本漏摆了。
const PAIRS: usize = 2;
const TANKS: usize = 10; // 八个给大堆芯，一个给乏燃料水池，一个给机组烧温水
const MAINS: usize = 8;
/// 新燃料棒的入口，相对控制器，按堆芯朝北写。
const FRESH: [i32; 3] = [-2, 0, 18];
/// 乏燃料棒的退料口，同上。
const SPENT: [i32; 3] = [2, 0, 18];
/// 一层格架靠外的一格，也相对控制器。
const GRID: [i32; 3] = [4, -11, 9];
/// 满盘 64 件组件，每件 9 根。
const RODS: u32 = 576;
/// 每个水罐装满。一成蒸汽不回水，满功率时每罐每秒约少 800 毫升，够用五个多小时。
const WATER_ML: u32 = 16_384_000;

/// 大设备的位置。
#[derive(Default)]
pub(crate) struct Grand {
    pools: Vec<BlockPos>,
    turbines: Vec<BlockPos>,
    tanks: Vec<BlockPos>,
    arrays: Vec<BlockPos>,
    basins: Vec<BlockPos>,
    stores: Vec<BlockPos>,
    houses: Vec<BlockPos>,
    desks: Vec<BlockPos>,
    screens: Vec<BlockPos>,
}

/// 大堆芯里的一格：厂区左半边的那座朝南摆，和朝北的相差半圈。
fn cell(pool: BlockPos, [x, y, z]: [i32; 3]) -> BlockPos {
    match pool.x < CENTER.x {
        true => off(pool, [-x, y, -z]),
        false => off(pool, [x, y, z]),
    }
}

/// 走到跟前看这一格有没有换上运转外观。
fn is_lit(game: &mut VoxelGame, at: BlockPos) -> Result<bool, String> {
    goto(game, at)?;
    settle(game, 2);
    let lines = crate::looks::check(game, &[("", at)]);
    Ok(lines.iter().all(|l| l.starts_with("ok")))
}

/// 一个能量口所属储能的存量（毫单位）。
fn stored(game: &mut VoxelGame, port: BlockPos) -> Option<u64> {
    let factory = &game.industry()?.shop.factory;
    let store = factory.power.site_store(port)?;
    Some(factory.plant.grid().stored(store))
}

/// 大楼从池底到天窗跨四层区块，核对用的加载范围上下只够三层；已载入的要再远一层才卸载，
/// 所以先站在池边、再站到楼上，整座楼就都在了。走两秒让厂房检测完，看大堆芯算不算在合格的厂房里。
fn is_sheltered(game: &mut VoxelGame, pool: BlockPos) -> Result<bool, String> {
    let middle = cell(pool, [0, 0, 9]);
    for (stand, heights) in [(0, [-14, 0, 16]), (17, [-14, 16, 34])] {
        // 池心有一根通到顶的控制棒导柱，站偏三格，免得被顶到屋顶上去。
        goto(game, off(middle, [3, stand, 0]))?;
        for x in [-26, -13, 0, 13, 26] {
            for y in heights {
                for z in [-24, -12, 0, 12, 24] {
                    wait_loaded(game, off(middle, [x, y, z]))?;
                }
            }
        }
    }
    settle(game, 5);
    advance_ms(game, 2_000);
    Ok(game.reactor_shelter(pool) == Some(true))
}

impl Grand {
    /// 两座反应堆大楼都要封闭、排风够，大堆芯才能开满。
    pub(crate) fn halls(&self, game: &mut VoxelGame, when: &str) -> Result<String, String> {
        let mut good = 0;
        for &pool in &self.pools {
            good += usize::from(is_sheltered(game, pool)?);
        }
        let what = format!("{when}在合格厂房里的大堆芯");
        Ok(count_line(&what, good, PAIRS))
    }

    /// 读数据时记下认得的方块。
    pub(crate) fn note(&mut self, name: &str, at: BlockPos) {
        match name {
            POOL => self.pools.push(at),
            TURBINE => self.turbines.push(at),
            TANK => self.tanks.push(at),
            ARRAY => self.arrays.push(at),
            nuclear_fuel::BASIN => self.basins.push(at),
            nuclear_store::STORE => self.stores.push(at),
            nuclear_warm::HOUSE => self.houses.push(at),
            nuclear_desk::DESK => self.desks.push(at),
            nuclear_desk::SCREEN => self.screens.push(at),
            _ => {}
        }
    }

    /// 数据里的数目对不对。
    pub(crate) fn counts(&self) -> Result<Vec<String>, String> {
        Ok(vec![
            count_line("数据里的大堆芯", self.pools.len(), PAIRS),
            count_line("数据里的整机汽轮机组", self.turbines.len(), PAIRS),
            count_line("数据里的大水罐", self.tanks.len(), TANKS),
            count_line("数据里的主蒸汽管", fed("main")?, MAINS),
            count_line("数据里的乏燃料水池", self.basins.len(), 1),
            count_line("数据里的干式贮存场", self.stores.len(), 1),
            count_line("数据里的退料管", fed("spent")?, PAIRS),
        ])
    }

    /// 给水罐装水，让储能阵列也收汽轮机的电，给堆芯装满一盘燃料。返回出错的说明。
    pub(crate) fn start(&self, game: &mut VoxelGame) -> Result<Vec<String>, String> {
        let mut bad = Vec::new();
        for &at in &self.tanks {
            if !fill_tank(game, at, WATER_ML)? {
                bad.push(format!("FAIL 大水罐 {at:?} 装不进水"));
            }
        }
        for &at in &self.arrays {
            goto(game, at)?;
            settle(game, 2);
            if !game.set_array_charge(at, true) {
                bad.push(format!("FAIL 储能阵列 {at:?} 没有成形"));
            }
        }
        for &pool in &self.pools {
            goto(game, pool)?;
            settle(game, 2);
            let ind = game.industry().ok_or("工业未装配")?;
            let rod = ind.items().id("fission_rod_fresh").map(|i| i.0);
            let rod = rod.ok_or("缺少物品 fission_rod_fresh")?;
            let put = ind.with_machine(cell(pool, FRESH), |m| m.input.insert(rod, RODS));
            if put != Some(RODS) {
                bad.push(format!("FAIL 大堆芯只装进 {put:?} 根燃料棒"));
            }
        }
        for &basin in &self.basins {
            bad.extend(nuclear_fuel::start(game, basin)?);
        }
        for &store in &self.stores {
            bad.extend(nuclear_store::start(game, store)?);
        }
        bad.extend(nuclear_warm::start(game, &self.houses)?);
        Ok(bad)
    }

    /// 两座堆芯退下来的燃料进同一口水池，凉透的再去干式贮存场。
    pub(crate) fn fuel(&self, game: &mut VoxelGame, when: &str) -> Result<Vec<String>, String> {
        let outlets: Vec<BlockPos> = self.pools.iter().map(|&p| cell(p, SPENT)).collect();
        let mut lines = Vec::new();
        for &basin in &self.basins {
            lines.extend(nuclear_fuel::check(game, basin, &outlets, when)?);
            for &store in &self.stores {
                let cooled = off(basin, nuclear_fuel::COOLED);
                lines.extend(nuclear_store::check(game, store, cooled, when)?);
            }
        }
        Ok(lines)
    }

    /// 堆芯在运转、格架发光，机组发的电存进了储能阵列。
    ///
    /// 两半边的管道不能同时载入，走到一边时另一边的堆芯会降到零待命，所以查每座之前先在它那边走 `ms` 毫秒。
    pub(crate) fn check(
        &self,
        game: &mut VoxelGame,
        when: &str,
        ms: u64,
    ) -> Result<Vec<String>, String> {
        let (mut running, mut glowing, mut charged) = (0, 0, 0);
        for &pool in &self.pools {
            if ms > 0 {
                let [x, y, z] = nuclear_loop::BIG;
                let side = if pool.x < CENTER.x { -x } else { x };
                nuclear_loop::run_half(game, CENTER, [side, y, z], ms)?;
            }
            running += usize::from(is_lit(game, pool)?);
            glowing += usize::from(is_lit(game, cell(pool, GRID))?);
        }
        for &array in &self.arrays {
            goto(game, array)?;
            settle(game, 2);
            charged += usize::from(stored(game, off(array, STORE_PORT)).is_some_and(|mu| mu > 0));
        }
        let desk = *self.desks.first().ok_or("数据里没有控制台")?;
        let mut lines = nuclear_desk::check(game, desk, &self.screens, PAIRS, when)?;
        lines.extend([
            count_line(&format!("{when}在运转的大堆芯"), running, PAIRS),
            count_line(&format!("{when}发光的燃料格架"), glowing, PAIRS),
            count_line(&format!("{when}存进大机组电的储能阵列"), charged, PAIRS),
        ]);
        lines.extend(nuclear_warm::check(game, &self.houses, when)?);
        Ok(lines)
    }
}
