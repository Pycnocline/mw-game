//! 逐事件推进。在同刻到货、开工后，只有新出现的开工机会才需要再分配。
use super::{read_lock, write_lock, Machine, Plant, Powered};
use crate::Recipe;

pub(crate) type OrderPolicy<'a> = dyn Fn(usize, &Machine) -> Option<(Recipe, u64)> + 'a;

impl Plant {
    /// Run to `target_ms`. Same inputs give the same state however the span is cut.
    pub fn advance_to(&mut self, target_ms: u64) -> Result<(), &'static str> {
        self.advance_events(target_ms, None)
    }

    pub(crate) fn advance_events(
        &mut self,
        target_ms: u64,
        orders: Option<&OrderPolicy<'_>>,
    ) -> Result<(), &'static str> {
        if target_ms < self.now {
            return Err("cannot move game time backwards");
        }
        self.close_resident();
        self.live.invalidate();
        self.parallel.invalidate();
        self.flush_ports();
        self.refresh_stale_ports();
        loop {
            if let Some(policy) = orders {
                self.prepare_orders(policy, &[])?;
            }
            let powered = loop {
                let (alloc, powered) = self.solve()?;
                self.flows = alloc;
                if let Some(policy) = orders {
                    // 开工腾出进料空间，也可能用完订单但仍有空槽。
                    if self.prepare_orders(policy, &powered)? {
                        continue;
                    }
                }
                break powered;
            };
            if self.now == target_ms {
                return Ok(());
            }
            let mut dt = target_ms - self.now;
            if let Some(e) = self.grid.next_event_ms(&self.flows) {
                dt = dt.min(e);
            }
            let mut safe_ms = u64::MAX;
            for (machine, state) in self.machines.values().zip(&powered) {
                let (next, safe) = read_lock(machine).event_limits(&state.running);
                dt = dt.min(next);
                safe_ms = safe_ms.min(safe);
            }
            for (_, client) in &self.clients {
                if let Some(e) = client.next_event_ms(self.now) {
                    dt = dt.min(e.saturating_sub(self.now).max(1));
                }
            }
            if dt > safe_ms {
                return Err("machine energy counter exhausted");
            }
            self.grid.advance(&self.flows, dt);
            if orders.is_some() {
                // 管线先走过去的区间，避免把区间末才完工的产物倒算成期初发货。
                for (_, client) in &mut self.clients {
                    client.deliver(self.now + dt);
                }
                self.flush_ports();
            }
            for (machine, state) in self.machines.values().zip(&powered) {
                let mut machine = write_lock(machine);
                machine.advance(dt, &state.running);
                machine.turn.wait(dt);
            }
            self.refresh_ports();
            self.now += dt;
        }
    }

    fn prepare_orders(
        &mut self,
        policy: &OrderPolicy<'_>,
        previous: &[Powered],
    ) -> Result<bool, &'static str> {
        if !previous.is_empty()
            && self.clients.is_empty()
            && !previous.iter().any(|p| p.starts.is_some_and(|n| n > 0))
        {
            return Ok(false);
        }
        for (_, client) in &mut self.clients {
            client.deliver(self.now);
        }
        self.flush_ports();
        let mut retry = false;
        for (row, (&id, cell)) in self.machines.iter().enumerate() {
            let mut m = write_lock(cell);
            if m.batches.len() >= m.slots {
                continue;
            }
            let exhausted = m.remaining_batches() == 0;
            if exhausted {
                let Some((recipe, count)) = policy(id, &m) else {
                    continue;
                };
                m.set_order(recipe, count, 0)?;
            }
            // 未获电的申请不重复试。重试只因到货解除阻塞或有空槽接到新单，
            // 每次成功开工至少占用一个槽，正耗时保证同刻不会再次释放。
            if let Some(last) = previous.get(row) {
                retry |= (exhausted || last.starts.is_none()) && m.startable().is_ok();
            }
        }
        Ok(retry)
    }
}
