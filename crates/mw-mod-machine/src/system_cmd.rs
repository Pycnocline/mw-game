//! 加工机器系统内部数据结构与命令执行。

use crate::cmd::MachineCmd;
use crate::decode::default_port;
use crate::system::{build_plant, FurnaceEntry, MachineEntry, MachineSystem, RackEntry};
use mw_machine::{
    CoolingRack, Furnace, FurnaceHandle, FurnaceRecipe, FurnaceSpec, Inventory, Machine,
};
use std::sync::{Arc, RwLock};

impl MachineSystem {
    pub(crate) fn apply_cmd(&mut self, now_ms: u64, cmd: MachineCmd) -> Result<Vec<u8>, String> {
        match cmd {
            MachineCmd::Power(watts) => {
                self.power_supply = watts;
                self.external_power = None;
                self.plant.grid_mut().set_free_output(0, watts);
                Ok(watts.to_le_bytes().to_vec())
            }
            MachineCmd::PlaceMachine {
                pos,
                tier,
                slots,
                cap,
            } => {
                if self.machines.contains_key(&pos) {
                    return Err("该位置已存在机器".into());
                }
                let mut port = default_port();
                port.node = usize::from(tier);
                port.tier = tier;
                let mach =
                    Machine::new(tier, slots, port, Inventory::new(cap), Inventory::new(cap));
                let id = self.plant.add_machine(mach);
                self.machines.insert(
                    pos,
                    MachineEntry {
                        id,
                        tier,
                        slots,
                        cap,
                    },
                );
                Ok((id as u32).to_le_bytes().to_vec())
            }
            MachineCmd::RemoveMachine(pos) => {
                let entry = self.machines.remove(&pos).ok_or("该位置没有机器")?;
                let items = self
                    .plant
                    .remove_machine(entry.id)
                    .map_or(0, |m| m.dismantle().into_iter().map(|(_, n)| n).sum());
                Ok(items.to_le_bytes().to_vec())
            }
            MachineCmd::Insert { pos, item, count } => {
                let entry = self.machines.get(&pos).ok_or("该位置没有机器")?;
                let taken = self.plant.machine_mut(entry.id).input.insert(item, count);
                Ok(taken.to_le_bytes().to_vec())
            }
            MachineCmd::Order {
                pos,
                recipe_id,
                batches,
            } => {
                let entry = self.machines.get(&pos).ok_or("该位置没有机器")?;
                let spec = self.recipes.get(&recipe_id).ok_or("未知配方编号")?;
                self.plant
                    .machine_mut(entry.id)
                    .set_order(spec.to_recipe(), batches, 0)
                    .map_err(str::to_string)?;
                Ok(batches.to_le_bytes().to_vec())
            }
            MachineCmd::Cancel(pos) => {
                let entry = self.machines.get(&pos).ok_or("该位置没有机器")?;
                self.plant.machine_mut(entry.id).cancel_order();
                Ok(Vec::new())
            }
            MachineCmd::PlaceFurnace {
                pos,
                heat_power,
                stations,
                temp_deg,
                duration_ms,
                power,
            } => {
                if self.furnaces.contains_key(&pos) {
                    return Err("该位置已存在熔炉".into());
                }
                let spec = FurnaceSpec {
                    port: default_port(),
                    heat_power,
                    stations,
                    brick_every: 20,
                };
                let recipe = FurnaceRecipe {
                    temp_deg,
                    duration_ms,
                    power,
                };
                let handle = FurnaceHandle(Arc::new(RwLock::new(Furnace::new(spec, recipe))));
                self.plant.add_client(Box::new(handle.clone()));
                self.furnaces.insert(
                    pos,
                    FurnaceEntry {
                        handle,
                        spec,
                        recipe,
                    },
                );
                Ok(Vec::new())
            }
            MachineCmd::FurnaceBricks { pos, count } => {
                let f = self.furnaces.get(&pos).ok_or("该位置没有熔炉")?;
                let mut guard = f.handle.0.write().unwrap_or_else(|e| e.into_inner());
                guard.add_bricks(count);
                Ok(guard.bricks().to_le_bytes().to_vec())
            }
            MachineCmd::FurnaceOrder {
                pos,
                batches,
                target_deg,
            } => {
                let f = self.furnaces.get(&pos).ok_or("该位置没有熔炉")?;
                let mut guard = f.handle.0.write().unwrap_or_else(|e| e.into_inner());
                guard.order(batches, target_deg).map_err(str::to_string)?;
                Ok(batches.to_le_bytes().to_vec())
            }
            MachineCmd::PlaceRack {
                pos,
                slots,
                cool_ms,
            } => {
                if self.racks.contains_key(&pos) {
                    return Err("该位置已存在冷却架".into());
                }
                let mut rack = CoolingRack::new(slots, cool_ms);
                rack.step(now_ms);
                self.racks.insert(
                    pos,
                    RackEntry {
                        rack,
                        slots,
                        cool_ms,
                    },
                );
                Ok(Vec::new())
            }
            MachineCmd::RackPut { pos, count } => {
                let r = self.racks.get_mut(&pos).ok_or("该位置没有冷却架")?;
                let accepted = r.rack.put(now_ms, count);
                Ok(accepted.to_le_bytes().to_vec())
            }
            MachineCmd::RackTake(pos) => {
                let r = self.racks.get_mut(&pos).ok_or("该位置没有冷却架")?;
                let took = r.rack.take(now_ms);
                Ok(took.to_le_bytes().to_vec())
            }
        }
    }

    pub(crate) fn rebuild_plant(
        strategy: crate::AllocStrategy,
        watts: u64,
        now_ms: u64,
    ) -> mw_machine::Plant {
        build_plant(strategy, watts, now_ms)
    }
}
