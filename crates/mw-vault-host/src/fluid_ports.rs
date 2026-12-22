//! 导入口和导出口的流体部分：库网与紧挨着的储罐之间搬运液体。
//!
//! 导入口把邻格储罐里的液体收进流体盘和单液巨库。导出口只往邻格储罐送指定的那一种：
//! 导出口挨着储罐时空手右键，在网络里现有的液体之间轮换，转一圈回到“不送液体”。
//! 节拍与物品共用（见 `ports`），一个口一拍最多搬 [`PORT_FLUID_ML`] 毫升（暂定值）。
//! 液体在库网里用工厂的液体编号记，和储罐存档一致。

use crate::ports::{EXPORT, IMPORT};
use crate::VaultNet;
use mw_factory_host::FactoryState;
use mw_vault::media::Medium;
use mw_vault::terminal::Terminal;
use mw_vault::vault::Stock;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, World};

/// 一个口一拍最多搬的毫升数。
pub const PORT_FLUID_ML: u32 = 1_000;

/// 口（前）能不能动用储罐（后），由宿主按容器锁回答。
pub type Allows<'a> = dyn Fn([i32; 3], [i32; 3]) -> bool + 'a;

/// 储罐所在的工厂状态和世界。
pub type Tanked<'a> = (&'a mut FactoryState, &'a World);

/// 邻格里是储罐、且允许这个口动用的位置。
fn tanks_near(
    pos: BlockPos,
    allows: &Allows<'_>,
    factory: &FactoryState,
    world: &World,
) -> Vec<BlockPos> {
    let here = [pos.x, pos.y, pos.z];
    crate::ports::SIDES
        .iter()
        .map(|s| [here[0] + s[0], here[1] + s[1], here[2] + s[2]])
        .filter(|&near| allows(here, near))
        .map(|[x, y, z]| BlockPos::new(x, y, z))
        .filter(|&near| factory.tanks.is_tank(world, near))
        .collect()
}

impl VaultNet {
    pub(crate) fn import_fluid(
        &mut self,
        pos: BlockPos,
        allows: &Allows<'_>,
        (factory, world): &mut Tanked<'_>,
    ) -> bool {
        let mut left = PORT_FLUID_ML;
        for near in tanks_near(pos, allows, factory, world) {
            let Some(tank) = factory.tanks.tank_at(world, near) else {
                continue;
            };
            let Ok(mut tank) = tank.write() else { continue };
            let Some((fluid, amount)) = tank.contents() else {
                continue;
            };
            let Some(mut stock) = self.network.stock(pos) else {
                return false;
            };
            let want = amount.min(left);
            let rest = stock.insert(Medium::Fluid, fluid, u64::from(want)).rest;
            // 收下多少才从罐里放多少，装不下的留在罐里。
            let taken = want - rest as u32;
            if taken > 0 {
                tank.drain(taken);
                left -= taken;
            }
            if left == 0 {
                break;
            }
        }
        left < PORT_FLUID_ML
    }

    pub(crate) fn export_fluid(
        &mut self,
        pos: BlockPos,
        allows: &Allows<'_>,
        (factory, world): &mut Tanked<'_>,
    ) -> bool {
        let Some(&fluid) = self.ports.fluids.get(&pos) else {
            return false;
        };
        let mut left = PORT_FLUID_ML;
        for near in tanks_near(pos, allows, factory, world) {
            let Some(tank) = factory.tanks.tank_at(world, near) else {
                continue;
            };
            let Ok(mut tank) = tank.write() else { continue };
            if tank.contents().is_some_and(|(f, _)| f != fluid) {
                continue;
            }
            let want = tank.space().min(left);
            if want == 0 {
                continue;
            }
            let taken =
                self.network
                    .take(pos, Medium::Fluid, fluid, u64::from(want), u64::from(want));
            let Some(Ok(n)) = taken else { continue };
            // 取出量不超过罐的空位，灌得进去。
            if tank.fill(fluid, n as u32).is_ok() {
                left -= n as u32;
            }
            if left == 0 {
                break;
            }
        }
        left < PORT_FLUID_ML
    }

    /// 只搬液体的一拍：服务端用，物品的导入导出口只在单机运行。返回是否搬动过。
    pub fn tick_fluid_ports(
        &mut self,
        blocks: &dyn BlockRegistry,
        mut tanks: Tanked<'_>,
        allows: &Allows<'_>,
        dt_ms: u64,
    ) -> bool {
        let beats = self.ports.beats(dt_ms);
        if beats == 0 {
            return false;
        }
        let at = self.port_positions();
        let mut moved = false;
        for _ in 0..beats {
            for &pos in &at {
                let name = tanks.1.block(pos).and_then(|id| blocks.def(id));
                match name.map(|d| d.name.as_str()) {
                    Some(IMPORT) => moved |= self.import_fluid(pos, allows, &mut tanks),
                    Some(EXPORT) => moved |= self.export_fluid(pos, allows, &mut tanks),
                    _ => {}
                }
            }
        }
        moved
    }

    /// `pos` 处的导出口现在指定的液体。
    pub fn port_fluid(&self, pos: BlockPos) -> Option<u32> {
        self.ports.fluids.get(&pos).copied()
    }

    /// 空手右键导出口：挨着储罐时换下一种液体。返回 `None` 表示不归液体管
    /// （没挨着储罐，或网络里没有液体且本来就没指定）。
    pub fn cycle_port_fluid(
        &mut self,
        pos: BlockPos,
        (factory, world): Tanked<'_>,
    ) -> Option<Option<u32>> {
        if tanks_near(pos, &|_, _| true, factory, world).is_empty() {
            return None;
        }
        self.next_port_fluid(pos)
    }

    /// 把导出口换到网络里的下一种液体，转一圈回到不送。没有可换的返回 `None`。
    /// 联机时服务端直接用它：点的是导出口，挨不挨储罐由下一拍决定。
    pub fn next_port_fluid(&mut self, pos: BlockPos) -> Option<Option<u32>> {
        let entries = self
            .network
            .entries(pos, &Terminal::default(), &|_, k| k.to_string())?;
        let now = self.ports.fluids.get(&pos).copied();
        let next = entries
            .iter()
            .filter(|e| e.medium == Medium::Fluid && e.count > 0)
            .map(|e| e.key)
            .filter(|&k| now.is_none_or(|n| k > n))
            .min();
        match next {
            Some(k) => {
                self.ports.fluids.insert(pos, k);
            }
            None => {
                self.ports.fluids.remove(&pos)?;
            }
        }
        Some(next)
    }
}
