use super::{faces, Pipes};
use crate::route::Arbiter;
use crate::store::ItemStore;
use crate::{Blocked, Cell};
use std::collections::{BTreeMap, VecDeque};

impl Pipes {
    /// Advance by integer game milliseconds. Zero retries blocked handoffs
    /// immediately after a topology, reservation or inventory change.
    pub fn advance(&mut self, mut ms: u64) {
        loop {
            self.settle();
            if ms == 0 {
                return;
            }
            let Some(next) = self.next_ms() else { return };
            let step = ms.min(u64::from(next)) as u32;
            for (at, t) in &mut self.cargo {
                let duration = self.segments[at].service_ms;
                t.packet.elapsed_ms += step.min(duration - t.packet.elapsed_ms);
            }
            ms -= u64::from(step);
            if step < next {
                return;
            }
        }
    }

    /// Time until another packet finishes service. None when idle or jammed.
    pub fn next_ms(&self) -> Option<u32> {
        self.packets()
            .map(|(c, p)| self.segments[&c].service_ms - p.elapsed_ms)
            .filter(|&ms| ms > 0)
            .min()
    }

    fn settle(&mut self) {
        let mut requests: BTreeMap<Cell, Vec<Cell>> = BTreeMap::new();
        self.drop_slower_paths();
        let mut ways = self.shared_ways();
        for at in self.cargo.keys().copied().collect::<Vec<_>>() {
            let t = &self.cargo[&at];
            if t.route.is_empty() && t.packet.destination != Some(at) {
                self.reroute(at, &mut ways);
            }
            let t = self.cargo.get_mut(&at).unwrap();
            if t.packet.elapsed_ms < self.segments[&at].service_ms {
                continue;
            }
            if t.packet.destination == Some(at) {
                self.book(at, None);
                let stack = self.cargo.remove(&at).unwrap().packet.stack;
                let n = self.docks.get_mut(&at).unwrap().chest.give(stack);
                debug_assert_eq!(n, stack.count);
            } else if let Some(&next) = t.route.last() {
                requests.entry(next).or_default().push(at);
                t.packet.blocked = Some(Blocked::ReceiverFull);
            }
        }
        self.handoff(requests);
    }

    // Start with free cells, then work upstream as each handoff frees a slot.
    // A full cycle has no free slot, so it waits without spinning. Only
    // already-serviced packets are in requests. No packet can move twice.
    fn handoff(&mut self, mut requests: BTreeMap<Cell, Vec<Cell>>) {
        let mut free: VecDeque<_> = requests
            .keys()
            .filter(|at| !self.cargo.contains_key(*at))
            .copied()
            .collect();
        while let Some(to) = free.pop_front() {
            let Some(contenders) = requests.remove(&to) else {
                continue;
            };
            let ready: Vec<_> = faces(to)
                .filter(|(_, c)| contenders.contains(c))
                .map(|(face, _)| face)
                .collect();
            let winner = self.merge.entry(to).or_default().pick(&ready);
            let (_, from) = faces(to).find(|&(face, _)| face == winner).unwrap();
            let mut t = self.cargo.remove(&from).unwrap();
            t.route.pop();
            t.packet.elapsed_ms = 0;
            t.packet.blocked = None;
            self.cargo.insert(to, t);
            free.push_back(from);
        }
    }
}
