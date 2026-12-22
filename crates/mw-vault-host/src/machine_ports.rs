//! 成批机器与库网之间的整批搬运：导入口把紧挨着的成批机器的出料全部收进网络，
//! 导出口把指定的那一种物品一次补满它的进料。按数量记账，不逐件搬。
//!
//! 成批机器是一批并多份配方的机器（`Machine::bulk() > 1`：成形的并行熔炉、致密压缩机、
//! 批量钻机）。普通机器仍走管线。节拍与导入导出口一样按游戏时间。

use crate::{PortUse, VaultNet, PORT_PERIOD_MS};
use mw_factory_host::FactoryState;
use mw_items::ItemId;
use mw_vault::channels::DeviceKind;
use mw_vault::media::Medium;
use mw_vault::vault::Stock;
use mw_vault_site::Role;
use mw_world::{BlockAccess, BlockPos};

const IMPORT: &str = "base:vault_port_in";
const EXPORT: &str = "base:vault_port_out";

impl VaultNet {
    /// 导入导出口对紧挨着的成批机器走 `dt_ms`。
    pub(crate) fn tick_machine_ports(
        &mut self,
        state: &mut FactoryState,
        world: &dyn BlockAccess,
        dt_ms: u64,
    ) {
        self.machine_ports_ms += dt_ms;
        if self.machine_ports_ms < PORT_PERIOD_MS {
            return;
        }
        self.machine_ports_ms %= PORT_PERIOD_MS;
        let ports: Vec<BlockPos> = self
            .network
            .site()
            .placed()
            .filter(|&(_, role)| role == Role::Device(DeviceKind::ExtPort))
            .map(|(pos, _)| pos)
            .collect();
        let factory = &mut state.industry.shop.factory;
        for pos in ports {
            let block = world.block(pos);
            let import = block.is_some() && block == self.port_blocks[0];
            let export = block.is_some() && block == self.port_blocks[1];
            if !import && !export {
                continue;
            }
            for side in crate::ports::SIDES {
                let near = pos.offset(side);
                let Some(id) = factory.machines.machine_at(near) else {
                    continue;
                };
                if factory.plant.machine(id).bulk() <= 1 {
                    continue;
                }
                if import {
                    self.take_output(pos, factory, id);
                } else {
                    self.fill_input(pos, factory, id);
                }
            }
        }
    }

    /// 出料全部收进网络，装不下的留在机器里。
    fn take_output(&mut self, port: BlockPos, factory: &mut mw_machine::Factory, id: usize) {
        let held: Vec<(u32, u32)> = factory.plant.machine(id).output.stock().collect();
        for (item, count) in held {
            let Some(mut stock) = self.network.stock(port) else {
                return;
            };
            let rest = stock.insert(Medium::Item, item, u64::from(count)).rest;
            let moved = count - u32::try_from(rest).unwrap_or(count).min(count);
            if moved > 0 {
                factory.plant.machine_mut(id).output.extract(item, moved);
            }
        }
    }

    /// 按导出口指定的物品把进料补满。
    fn fill_input(&mut self, port: BlockPos, factory: &mut mw_machine::Factory, id: usize) {
        let PortUse::Shows(Some(ItemId(item))) = self.use_port(port, EXPORT, None) else {
            return;
        };
        let room = u64::from(factory.plant.machine(id).input.space(item));
        let have = self
            .network
            .stock(port)
            .map_or(0, |s| s.total(Medium::Item, item));
        let want = room.min(have);
        if want == 0 {
            return;
        }
        if let Some(Ok(got)) = self.network.take(port, Medium::Item, item, want, want) {
            let got = u32::try_from(got).unwrap_or(u32::MAX);
            factory.plant.machine_mut(id).input.insert(item, got);
        }
    }

    /// 导入口和导出口的方块编号。
    pub(crate) fn port_block_ids(
        blocks: &dyn mw_world::BlockRegistry,
    ) -> [Option<mw_world::BlockId>; 2] {
        [IMPORT, EXPORT].map(|name| blocks.lookup(name))
    }
}
