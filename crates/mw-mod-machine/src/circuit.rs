//! 组合入口在一个时刻联合结算用电端与发电端。接线编号由拓扑派生，读档后重新绑定。
use crate::MachineSystem;
use mw_machine::{Furnace, Plant};
use mw_world::BlockPos;
use std::collections::BTreeMap;

impl MachineSystem {
    /// 负载上次结算边界。用来识别并避免同一毫秒重复结算。
    pub fn circuit_time(&self) -> u64 {
        self.plant.now_ms()
    }

    /// 按稳定顺序列出所有用电端，冷却架为无源设备。
    pub fn terminals(&self) -> Vec<BlockPos> {
        self.machines
            .keys()
            .chain(self.furnaces.keys())
            .copied()
            .collect()
    }

    /// 用本轮拓扑结算机器和熔炉。供电端保有电网，负载端保有在制和订单。
    pub fn settle_circuit(
        &mut self,
        now: u64,
        nodes: &BTreeMap<BlockPos, usize>,
        run: impl FnOnce(&mut Plant),
    ) {
        for (p, m) in &self.machines {
            self.plant.machine_mut(m.id).set_node(nodes[p]);
        }
        for (p, f) in &mut self.furnaces {
            if f.spec.port.node != nodes[p] || f.spec.port.tier != 1 {
                let mut furnace = f.handle.0.write().unwrap_or_else(|e| e.into_inner());
                let saved = furnace.capture();
                f.spec.port.node = nodes[p];
                f.spec.port.tier = 1;
                *furnace = Furnace::new(f.spec, f.recipe);
                furnace.restore(saved);
            }
        }
        run(&mut self.plant);
        self.physical = Some(now);
        self.now_ms = now;
        for rack in self.racks.values_mut() {
            rack.rack.step(now);
        }
        let flows = self.plant.flows();
        let granted = flows.loads.iter().map(|l| l.granted).sum();
        let supplied = flows.source_out.iter().chain(&flows.store_out).sum();
        self.external_power = Some((supplied, granted));
    }

    pub(crate) fn disconnected(&mut self, now: u64) {
        self.plant.grid_mut().set_free_output(0, 0);
        let nodes = self.terminals().into_iter().map(|p| (p, 1)).collect();
        self.settle_circuit(now, &nodes, |plant| {
            plant.advance_to(now).expect("单调调度");
        });
    }
}
