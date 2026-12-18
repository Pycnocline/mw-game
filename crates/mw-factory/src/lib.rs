//! One finite production line. The caller supplies elapsed game milliseconds
//! and the five live connections. Neither rendering nor wall time enters here.
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

use mw_core::Recipe;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

mod checkpoint;
mod production;
mod view;

const GEAR: Recipe = Recipe {
    press_batch_ms: 10_000,
    transport_ms: 15_000,
    assembly_batch_ms: 12_000,
};
const BATCH: u32 = 100;
const INITIAL_RAW: u32 = 20_000;
const RAW_CAPACITY: u32 = 30_000;
const CAPACITY: u32 = 10_000;
const QUEUE_BATCHES: usize = 32;
const MAX_ORDERS: usize = 256;
// Keep the clock and projected finish times exact in a browser, including
// the worst-case serial processing of every batch in the bounded order book.
const CLOCK_LIMIT: u64 = 9_000_000_000_000_000;

const PRESS: u32 = 1;
const ASSEMBLY: u32 = 2;
const PIPE: u32 = 4;
const OUTPUT: u32 = 8;
const WAREHOUSE: u32 = 16;
const ALL: u32 = PRESS | ASSEMBLY | PIPE | OUTPUT | WAREHOUSE;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Ticket {
    units: u32,
    reserved: u32,
    started: u32,
    delivered: u32,
    // Batches that were already in process at cancellation go to public stock.
    surplus: u32,
    cancelled: bool,
    completed_at: Option<u64>,
}

impl Ticket {
    fn needs_material(&self) -> bool {
        !self.cancelled && self.started == 0 && self.reserved == 0
    }
}

// Within the line a batch is uniquely owned by a single stage. Orders are
// never renumbered. The external id is the zero-based ticket index plus one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Work {
    ticket: usize,
    progress: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    version: u32,
    now_ms: u64,
    links: u32,
    supplied: u32,
    raw: u32,
    stock: u32,
    collected: u32,
    orders: Vec<Ticket>,
    press: Option<Work>,
    transit: VecDeque<Work>,
    waiting: VecDeque<usize>,
    assembly: Option<Work>,
}

/// The private state can only be deserialized through validated restoration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Factory(State);

impl Default for Factory {
    fn default() -> Self {
        Self(State {
            version: 1,
            now_ms: 0,
            links: ALL,
            supplied: INITIAL_RAW,
            raw: INITIAL_RAW,
            stock: 0,
            collected: 0,
            orders: Vec::new(),
            press: None,
            transit: VecDeque::new(),
            waiting: VecDeque::new(),
            assembly: None,
        })
    }
}

impl Factory {
    /// Every successful call commits in sequence. A rejected command is atomic.
    /// `links` replaces all five flags in one transaction. `collect 0` takes all.
    pub fn command(&mut self, action: &str, value: u32) -> Result<(), String> {
        if action == "advance" {
            self.0.advance(value, true)?;
        } else {
            self.0.apply(action, value, BATCH)?;
            self.0.reserve();
            self.0.settle(BATCH, true);
        }
        debug_assert!(self.0.valid());
        Ok(())
    }

    /// Advance to a boundary, finish the work due there, apply the commands
    /// in the supplied sequence and only then allocate new batches. A failed
    /// group rolls back the entire transaction including the elapsed time.
    pub fn command_group(&mut self, delta_ms: u32, commands: &[(&str, u32)]) -> Result<(), String> {
        let mut next = self.0.clone();
        next.advance(delta_ms, false)?;
        for &(action, value) in commands {
            next.apply(action, value, BATCH)?;
        }
        next.reserve();
        next.settle(BATCH, true);
        debug_assert!(next.valid());
        self.0 = next;
        Ok(())
    }
}

impl State {
    fn connected(&self, mask: u32) -> bool {
        self.links & mask == mask
    }

    fn available(&self) -> u32 {
        self.raw - self.orders.iter().map(|o| o.reserved).sum::<u32>()
    }

    fn apply(&mut self, action: &str, value: u32, batch: u32) -> Result<(), String> {
        match action {
            "links" if value <= ALL => self.links = value,
            "order" => {
                if value == 0 || value > RAW_CAPACITY || value % batch != 0 {
                    return Err("订单数量须为整批，且不能超过原料仓容量".into());
                }
                if self.orders.len() >= MAX_ORDERS {
                    return Err("本次试玩的订单记录已满".into());
                }
                self.orders.push(Ticket {
                    units: value,
                    reserved: 0,
                    started: 0,
                    delivered: 0,
                    surplus: 0,
                    cancelled: false,
                    completed_at: None,
                });
            }
            "cancel" => {
                let ticket = value
                    .checked_sub(1)
                    .and_then(|i| self.orders.get_mut(i as usize))
                    .ok_or("找不到订单")?;
                if ticket.completed_at.is_none() {
                    ticket.cancelled = true;
                    ticket.reserved = 0;
                }
            }
            "collect" | "supply" if !self.connected(WAREHOUSE) => return Err("请先放置仓库".into()),
            "collect" => {
                let count = if value == 0 { self.stock } else { value };
                if count > self.stock {
                    return Err("成品库存不足".into());
                }
                self.stock -= count;
                self.collected += count;
            }
            "supply" => {
                if value == 0 || value > RAW_CAPACITY - self.raw {
                    return Err("补料数量须为正且不能超过原料仓剩余容量".into());
                }
                self.supplied += value;
                self.raw += value;
            }
            _ => return Err("无效的生产指令".into()),
        }
        Ok(())
    }

    fn reserve(&mut self) {
        let mut free = self.available();
        // Strict order, whole reservations only. No later job can steal
        // the last units while the head of the queue waits for a delivery.
        for ticket in self.orders.iter_mut().filter(|o| o.needs_material()) {
            if ticket.units > free {
                break;
            }
            ticket.reserved = ticket.units;
            free -= ticket.units;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_eighty_piece_orders_compete_for_one_hundred_inputs() {
        // Scale the lot size for the small inventory example in the roadmap.
        let mut s = Factory::default().0;
        s.raw = 100;
        s.supplied = 100;
        s.links = ALL ^ PRESS;
        s.apply("order", 80, 10).unwrap();
        s.apply("order", 80, 10).unwrap();
        s.reserve();
        s.settle(10, true);
        assert_eq!(s.raw, 100);
        assert_eq!(s.orders[0].reserved, 80);
        assert_eq!(s.available(), 20);
        assert_eq!(s.orders[1].reserved, 0);
        assert_eq!(s.orders[1].units - s.available(), 60);
        for _ in 0..2 {
            s.apply("cancel", 1, 10).unwrap();
            s.reserve();
            s.settle(10, true);
            assert_eq!(s.orders[0].reserved, 0);
            assert_eq!(s.orders[1].reserved, 80);
            assert_eq!(s.available(), 20);
            assert_eq!(s.raw, 100);
        }
    }
}
