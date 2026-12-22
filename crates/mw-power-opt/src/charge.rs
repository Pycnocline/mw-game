use crate::flow::{push, slot, Network, State};
use mw_power::{AllocInput, Allocation, ChargeMode, SourceKind, TermStatus};
impl State {
    pub fn charge(mut self, i: &AllocInput, net: &Network) -> Allocation {
        let ns = i.spec.sources.len();
        let mut result = Allocation {
            loads: self.loads,
            source_out: vec![0; ns],
            store_in: vec![0; i.spec.stores.len()],
            store_out: vec![0; i.spec.stores.len()],
            link_used: Vec::new(),
        };
        for (k, s) in net.supplies.iter().enumerate() {
            if s.index < ns {
                result.source_out[s.index] = self.out[k]
            } else {
                result.store_out[s.index - ns] = self.out[k]
            }
        }
        for f in &mut self.flow {
            *f = f.abs()
        }
        for (j, store) in i.spec.stores.iter().enumerate() {
            if i.topo.store_status[j] != TermStatus::Ok {
                continue;
            }
            let mut room = i.store_room[j].min(store.port.capacity());
            if let Some(k) = slot(i.spec, j) {
                let used: u64 = (0..i.spec.stores.len())
                    .filter(|&v| slot(i.spec, v) == Some(k))
                    .map(|v| result.store_in[v])
                    .sum();
                let limit = i.store_room[k].min(i.spec.stores[k].port.capacity());
                room = room.min(limit - used);
            }
            for s in &net.supplies {
                if room == 0 {
                    break;
                }
                let Some(src) = i.spec.sources.get(s.index) else {
                    continue;
                };
                if src.kind != SourceKind::Free && store.charge != ChargeMode::Any {
                    continue;
                }
                let n = push(
                    net,
                    &mut self.flow,
                    s.node,
                    store.port.node,
                    room.min(s.cap - result.source_out[s.index]),
                    true,
                );
                result.source_out[s.index] += n;
                result.store_in[j] += n;
                room -= n;
            }
        }
        result
    }
}
