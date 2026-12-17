//! Project delivery times and explain shortages without changing the order book.
use super::{Factory, State, BATCH, CAPACITY, GEAR, OUTPUT, RAW_CAPACITY, WAREHOUSE};
use serde_json::{json, Value};

impl Factory {
    /// Project all orders once on an isolated copy with unchanged connections
    /// and no future external inputs. Prediction can never deliver real stock.
    pub fn view(&self) -> Value {
        let s = &self.0;
        let forecast = s.forecast();
        let stall = forecast.stall();
        let available = s.available();
        // When several tickets are waiting, assign the unreserved balance
        // hypothetically in FIFO order so the same spare pieces are not
        // subtracted twice when explaining the shortage.
        let mut free = available;
        let mut blocked = None;
        let orders: Vec<_> = s
            .orders
            .iter()
            .enumerate()
            .map(|(index, ticket)| {
                let eta = forecast.orders[index].completed_at;
                let shortage = if ticket.needs_material() {
                    let missing = ticket.units.saturating_sub(free);
                    free = free.saturating_sub(ticket.units);
                    missing
                } else {
                    0
                };
                let reason = if ticket.cancelled || eta.is_some() {
                    None
                } else if ticket.needs_material() {
                    Some("raw_shortage")
                } else {
                    stall
                };
                let status = if ticket.cancelled {
                    "cancelled"
                } else if ticket.completed_at.is_some() {
                    "complete"
                } else if reason.is_some() {
                    "blocked"
                } else if ticket.started > 0 {
                    "running"
                } else {
                    "queued"
                };
                blocked = blocked.or(reason);
                json!({
                    "id": index+1, "units": ticket.units,
                    "delivered": ticket.delivered, "reserved": ticket.reserved,
                    "shortage": shortage, "status": status, "eta_ms": eta,
                    "blocked_reason": reason,
                })
            })
            .collect();
        json!({
            "now_ms": s.now_ms, "links": s.links, "batch_units": BATCH,
            "raw": s.raw, "raw_capacity": RAW_CAPACITY, "reserved": s.raw-available,
            "available": available, "stock": s.stock, "capacity": CAPACITY,
            "collected": s.collected, "delivered": s.collected + s.stock,
            "pressing": u32::from(s.press.is_some()) * BATCH,
            "press_progress_ms": s.press.map_or(0, |work| work.progress),
            "assembling": u32::from(s.assembly.is_some()) * BATCH,
            "assembly_progress_ms": s.assembly.map_or(0, |work| work.progress),
            "in_transit": s.transit.len() as u32 * BATCH,
            "transit_progress_ms": s.transit.iter().map(|w|w.progress).collect::<Vec<_>>(),
            "waiting": s.waiting.len() as u32 * BATCH,
            "blocked_reason": blocked.or(stall), "orders": orders,
        })
    }
}

impl State {
    // Called only when no more internal events can occur. Explain the first
    // downstream obstruction, even for a cancelled batch still in flight.
    fn stall(&self) -> Option<&'static str> {
        if let Some(w) = self.assembly {
            if w.progress < GEAR.assembly_batch_ms {
                return Some("assembly_power_off");
            }
            if !self.connected(WAREHOUSE) {
                return Some("warehouse_missing");
            }
            if !self.connected(OUTPUT) {
                return Some("output_broken");
            }
            return Some("warehouse_full");
        }
        if !self.waiting.is_empty() {
            return Some("assembly_power_off");
        }
        if !self.transit.is_empty() {
            return Some("pipe_broken");
        }
        if let Some(w) = self.press {
            return Some(if w.progress == GEAR.press_batch_ms {
                "pipe_broken"
            } else {
                "press_power_off"
            });
        }
        if self.orders.iter().any(|o| o.reserved > 0) {
            return Some(if !self.connected(WAREHOUSE) {
                "warehouse_missing"
            } else {
                "press_power_off"
            });
        }
        None
    }
}
