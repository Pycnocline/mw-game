//! 终端列表与接线结果只在拓扑变化时失效，宿主可在多次结算间复用相同映射。
use super::Blocks;
use mw_machine::Factory;
use mw_world::BlockPos;
use std::collections::BTreeMap;
use std::sync::Arc;

pub(super) struct Wiring {
    terminals: Arc<[BlockPos]>,
    nodes: Arc<BTreeMap<BlockPos, usize>>,
}

impl Blocks {
    /// 由宿主在同一提交边界内临时接入外部负载。拓扑变化时才重建网络。
    pub fn settle(
        &mut self,
        now: u64,
        terminals: Vec<BlockPos>,
        apply: impl FnOnce(&BTreeMap<BlockPos, usize>, &mut Factory),
    ) -> bool {
        let shared = match &self.wiring {
            Some(w) if w.terminals.as_ref() == terminals.as_slice() => Arc::clone(&w.terminals),
            _ => terminals.into(),
        };
        self.settle_shared(now, shared, |nodes, factory| apply(nodes, factory))
    }

    /// 接入不可变终端列表，复用接线结果。相同列表实例跳过逐项比较。
    /// 接线改变后返回新的映射，之前保留的映射仍描述原来的接线。
    pub fn settle_shared(
        &mut self,
        now: u64,
        terminals: Arc<[BlockPos]>,
        apply: impl FnOnce(&Arc<BTreeMap<BlockPos, usize>>, &mut Factory),
    ) -> bool {
        if let Some(w) = self
            .wiring
            .as_mut()
            .filter(|w| Arc::ptr_eq(&w.terminals, &terminals) || w.terminals == terminals)
        {
            // 即使本次按内容命中，下次也能直接按调用方现在持有的实例判断。
            w.terminals = terminals;
        } else {
            let mut all = self.factory.power.positions();
            all.extend_from_slice(&terminals);
            let mut net = self.factory.cables.network(&all);
            // 旧版独立域可在同一坐标放设备。保留旧物品，重叠负载停机到玩家移走一方。
            let occupied = terminals
                .iter()
                .filter(|p| self.blocks.contains_key(p))
                .copied()
                .collect::<Vec<_>>();
            let tiers = self.factory.driven_tiers(&net);
            let grid = self.factory.plant.grid_mut();
            grid.defer_topology();
            grid.set_network(net.nodes + occupied.len(), net.links.clone());
            self.factory.power.rewire(grid, &net, &tiers);
            grid.finish_topology();
            for (i, p) in occupied.into_iter().enumerate() {
                net.attach.insert(p, net.nodes + i);
            }
            self.wiring = Some(Wiring {
                terminals,
                nodes: Arc::new(net.attach),
            });
        }
        let before = self.energies();
        apply(&self.wiring.as_ref().unwrap().nodes, &mut self.factory);
        debug_assert_eq!(self.factory.plant.now_ms(), now);
        before != self.energies()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settle(blocks: &mut Blocks, terminals: Arc<[BlockPos]>) -> Arc<BTreeMap<BlockPos, usize>> {
        let mut mapping = None;
        assert!(!blocks.settle_shared(0, terminals, |nodes, _| {
            mapping = Some(Arc::clone(nodes));
        }));
        mapping.unwrap()
    }

    #[test]
    fn equal_lists_share_the_mapping_until_a_terminal_or_wire_changes() {
        let mut blocks = Blocks::new().unwrap();
        let left = BlockPos::new(-1, 0, 0);
        let right = BlockPos::new(1, 0, 0);
        let list: Arc<[BlockPos]> = Arc::from([left, right]);
        let before = settle(&mut blocks, list.clone());
        assert_ne!(before[&left], before[&right]);
        assert!(Arc::ptr_eq(&before, &settle(&mut blocks, list.clone())));
        let other: Arc<[BlockPos]> = Arc::from(list.as_ref());
        assert!(!Arc::ptr_eq(&list, &other));
        assert!(Arc::ptr_eq(&before, &settle(&mut blocks, other.clone())));
        assert!(Arc::ptr_eq(
            &blocks.wiring.as_ref().unwrap().terminals,
            &other
        ));
        assert!(!blocks.settle(0, list.to_vec(), |nodes, _| {
            assert!(std::ptr::eq(nodes, before.as_ref()));
        }));

        let middle = BlockPos::new(0, 0, 0);
        blocks.edit(0, middle, Some("base:wire")).unwrap();
        let wired = settle(&mut blocks, other.clone());
        assert!(!Arc::ptr_eq(&before, &wired));
        assert_eq!(wired[&left], wired[&right]);
        assert_ne!(before[&left], before[&right]);
        blocks.edit(0, middle, None).unwrap();
        let removed = settle(&mut blocks, other);
        assert_ne!(removed[&left], removed[&right]);
        let one = settle(&mut blocks, Arc::from([left]));
        assert!(!one.contains_key(&right));
    }
}
