//! 服务端的库网导入导出口：规则在 `mw_vault_host`，这里把世界、箱子和储罐接给它。
//!
//! 箱子的改动与工厂线写箱子一样不进交接日志：崩溃重放按游戏时间重新算出。

use super::FactoryHost;
use mw_items::ItemStack;
use mw_mod_containers::hopper::{port, HopperWorld};
use mw_mod_containers::{Chest, Containers};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, World};

pub(super) struct PortWorld<'a> {
    pub(super) world: &'a World,
    pub(super) blocks: &'a dyn BlockRegistry,
    pub(super) chests: &'a mut Containers,
}

fn at(p: [i32; 3]) -> BlockPos {
    BlockPos::new(p[0], p[1], p[2])
}

impl HopperWorld for PortWorld<'_> {
    fn block_name(&self, pos: [i32; 3]) -> Option<&str> {
        let id = self.world.block(at(pos))?;
        self.blocks.def(id).map(|d| d.name.as_str())
    }

    fn slots(&mut self, pos: [i32; 3]) -> Option<Vec<Option<ItemStack>>> {
        self.block_name(pos).and_then(port)?;
        // 换算抽屉按小件记数，口不直接改。
        let chest = self.chests.get(pos).filter(|c| !Chest::converting(c))?;
        Some(chest.slots().to_vec())
    }

    fn set_slots(&mut self, pos: [i32; 3], slots: Vec<Option<ItemStack>>) {
        self.chests.set_slots(pos, slots);
    }

    fn allows(&self, from: [i32; 3], target: [i32; 3]) -> bool {
        let locks = &self.chests.locks;
        let owner = locks.get(from).map_or(0, |a| a.owner());
        locks.allows(target, owner)
    }
}

impl FactoryHost {
    /// 导入导出口紧挨着的格子；里面的熔炉要先补算到现在，口才能动。
    pub(in crate::authority) fn vault_port_neighbors(&mut self) -> Vec<[i32; 3]> {
        let Some(v) = self.vault.as_mut() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for p in v.net.port_positions() {
            for d in [-1, 1] {
                out.push([p.x + d, p.y, p.z]);
                out.push([p.x, p.y + d, p.z]);
                out.push([p.x, p.y, p.z + d]);
            }
        }
        out
    }

    /// 库存信号口现在要送进电路的强度。
    pub(in crate::authority) fn vault_signals(&self) -> Vec<(BlockPos, Option<u8>)> {
        let vault = self.vault.as_ref();
        vault.map_or_else(Vec::new, |v| v.net.signal_outputs().collect())
    }

    /// 导入导出口按游戏时间搬物品和液体，返回是否搬动过。
    pub(in crate::authority::factory) fn tick_vault_ports(
        &mut self,
        dt_ms: u64,
        chests: &mut Containers,
    ) -> bool {
        let Some(v) = self.vault.as_mut() else {
            return false;
        };
        let mut world = PortWorld {
            world: &self.mirror,
            blocks: &v.blocks,
            chests,
        };
        let tanks = (&mut self.state, &self.mirror);
        v.net.tick_ports(&mut world, &v.items, dt_ms, Some(tanks))
    }
}
