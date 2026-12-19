//! 组合入口在一个时刻联合结算用电端与发电端。接线编号由拓扑派生，读档后重新绑定。
use crate::system::MachineEntry;
use crate::MachineSystem;
use mw_machine::{Furnace, Plant};
use mw_world::BlockPos;
use std::collections::BTreeMap;
use std::sync::Arc;

// 装拆用电端及读档时丢弃。保留映射本身，防止旧地址被其他拓扑复用。
#[derive(Default)]
pub(crate) struct CircuitCache {
    terminals: Option<Arc<[BlockPos]>>,
    binding: Option<Binding>,
}

struct Binding {
    nodes: Arc<BTreeMap<BlockPos, usize>>,
    ports: Arc<[(usize, usize)]>,
}

// 两表都按位置排序，跳过熔炉等其他端口，不改变机器的接入优先级。
fn machine_ports<'a>(
    machines: &'a BTreeMap<BlockPos, MachineEntry>,
    nodes: &'a BTreeMap<BlockPos, usize>,
) -> impl Iterator<Item = (usize, usize)> + 'a {
    let mut terminals = nodes.iter();
    machines.iter().map(move |(p, m)| {
        let (_, &node) = terminals
            .find(|(pos, _)| *pos == p)
            .expect("machine terminal");
        (m.id, node)
    })
}

impl MachineSystem {
    /// 负载上次结算边界。用来识别并避免同一毫秒重复结算。
    pub fn circuit_time(&self) -> u64 {
        self.plant.now_ms()
    }

    /// 按稳定顺序列出所有用电端，冷却架为无源设备。
    pub fn terminals(&self) -> Vec<BlockPos> {
        if let Some(terminals) = &self.circuit.terminals {
            return terminals.to_vec();
        }
        self.machines
            .keys()
            .chain(self.furnaces.keys())
            .copied()
            .collect()
    }

    /// 同一组机器和熔炉共享端口列表。装拆用电端或读档后重新生成。
    pub fn shared_terminals(&mut self) -> Arc<[BlockPos]> {
        if let Some(terminals) = &self.circuit.terminals {
            return Arc::clone(terminals);
        }
        let terminals: Arc<[BlockPos]> = self.terminals().into();
        self.circuit.terminals = Some(Arc::clone(&terminals));
        terminals
    }

    /// 用共享的拓扑映射结算。相同映射与设备表只需编译一次机器接线。
    pub fn settle_shared_circuit(
        &mut self,
        now: u64,
        nodes: &Arc<BTreeMap<BlockPos, usize>>,
        run: impl FnOnce(&mut Plant),
    ) {
        let cached = &mut self.circuit.binding;
        if cached
            .as_ref()
            .is_some_and(|b| !Arc::ptr_eq(&b.nodes, nodes))
        {
            *cached = None;
        }
        let binding = cached.get_or_insert_with(|| Binding {
            nodes: Arc::clone(nodes),
            ports: machine_ports(&self.machines, nodes).collect(),
        });
        self.plant.bind_machine_nodes(&binding.ports);
        self.finish_circuit(now, nodes, run);
    }

    /// 用本轮拓扑结算机器和熔炉。供电端保有电网，负载端保有在制和订单。
    pub fn settle_circuit(
        &mut self,
        now: u64,
        nodes: &BTreeMap<BlockPos, usize>,
        run: impl FnOnce(&mut Plant),
    ) {
        for (id, node) in machine_ports(&self.machines, nodes) {
            self.plant.set_machine_node(id, node);
        }
        self.finish_circuit(now, nodes, run);
    }

    fn finish_circuit(
        &mut self,
        now: u64,
        nodes: &BTreeMap<BlockPos, usize>,
        run: impl FnOnce(&mut Plant),
    ) {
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
