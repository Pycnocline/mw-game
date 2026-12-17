//! A bounded, versioned checkpoint. Reopening it consumes no game time.
use super::*;

impl Factory {
    pub fn save(&self) -> String {
        // The wire state consists only of bounded integers, booleans and arrays.
        serde_json::to_string(&self.0).expect("serializable factory state")
    }

    pub fn restore(s: &str) -> Result<Self, String> {
        if s.len() > 128 * 1024 {
            return Err("产线存档过大".into());
        }
        let state: State = serde_json::from_str(s).map_err(|_| "产线存档格式错误")?;
        if !state.valid() {
            return Err("产线存档版本、库存或批次记录无效".into());
        }
        Ok(Self(state))
    }
}

impl State {
    pub(super) fn valid(&self) -> bool {
        if self.version != 1
            || self.links > ALL
            || self.now_ms > CLOCK_LIMIT
            || self.raw > RAW_CAPACITY
            || self.stock > CAPACITY
            || self.supplied < INITIAL_RAW
            || self.orders.len() > MAX_ORDERS
            || self.transit.len() + self.waiting.len() > QUEUE_BATCHES
            || self.press.is_some_and(|w| w.progress > GEAR.press_batch_ms)
            || self
                .assembly
                .is_some_and(|w| w.progress > GEAR.assembly_batch_ms)
        {
            return false;
        }
        let first_arrival = GEAR.press_batch_ms + GEAR.transport_ms;
        if self.press.is_some_and(|w| w.progress > self.now_ms)
            || self
                .assembly
                .is_some_and(|w| first_arrival + w.progress > self.now_ms)
            || (!self.waiting.is_empty() && first_arrival > self.now_ms)
        {
            return false;
        }
        let mut progress = GEAR.transport_ms - 1;
        for w in &self.transit {
            if w.progress > progress || GEAR.press_batch_ms + w.progress > self.now_ms {
                return false;
            }
            progress = w.progress;
        }

        // Count every physical batch before comparing the per-order ledgers.
        let mut held = vec![0; self.orders.len()];
        let mut last = 0;
        for index in self
            .assembly
            .iter()
            .map(|w| w.ticket)
            .chain(self.waiting.iter().copied())
            .chain(self.transit.iter().map(|w| w.ticket))
            .chain(self.press.iter().map(|w| w.ticket))
        {
            if index < last || index >= held.len() {
                return false;
            }
            held[index] += BATCH;
            last = index;
        }
        // All validated counters fit in 256 orders of at most 30,000 units.
        let (mut reserved, mut consumed, mut produced) = (0, 0, 0);
        let mut waiting_for_raw = false;
        let mut awaiting_start = false;
        let mut awaiting_delivery = false;
        for (t, work) in self.orders.iter().zip(held) {
            // Reject a later reservation, start or delivery that would have
            // skipped an earlier ticket at that stage.
            if (waiting_for_raw && t.reserved != 0)
                || (awaiting_start && t.started != 0)
                || (awaiting_delivery && (t.delivered != 0 || t.surplus != 0))
            {
                return false;
            }
            waiting_for_raw |= t.needs_material();
            awaiting_start |= waiting_for_raw || t.reserved != 0;
            awaiting_delivery |= awaiting_start || work != 0;
            if t.units == 0
                || t.units > RAW_CAPACITY
                || [t.units, t.started, t.reserved, t.delivered, t.surplus]
                    .iter()
                    .any(|&v| v > t.units || v % BATCH != 0)
                || t.started != t.delivered + t.surplus + work
                || t.completed_at.is_some() != (t.delivered == t.units)
                || t.completed_at.is_some_and(|at| {
                    at > self.now_ms
                        || at < GEAR.press_batch_ms + GEAR.transport_ms + GEAR.assembly_batch_ms
                })
                || (t.cancelled && (t.reserved != 0 || t.completed_at.is_some()))
                || (!t.cancelled
                    && (t.surplus != 0
                        || (!t.needs_material() && t.started + t.reserved != t.units)))
            {
                return false;
            }
            reserved += t.reserved;
            consumed += t.started;
            produced += t.delivered + t.surplus;
        }
        let presses = u64::from(consumed / BATCH);
        let assemblies = u64::from(produced / BATCH);
        if presses.saturating_sub(1) * GEAR.press_batch_ms > self.now_ms
            || (assemblies > 0 && first_arrival + assemblies * GEAR.assembly_batch_ms > self.now_ms)
            || self.supplied != self.raw + consumed
            || reserved > self.raw
            || u64::from(produced) != u64::from(self.stock) + u64::from(self.collected)
        {
            return false;
        }

        // Only accept fully settled states. Restore must never implicitly
        // dispatch a batch, reserve inputs, or change the completion clock.
        let mut settled = self.clone();
        settled.reserve();
        settled.settle(BATCH, true);
        settled == *self
    }
}
