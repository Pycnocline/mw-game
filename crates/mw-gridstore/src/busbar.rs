use crate::{port_cap, Units};
pub const BUSBAR_SEGMENT_MAX: u32 = 64;

pub fn busbar_capacity(level: u8) -> Units {
    match level {
        1 => 3000,
        2 => 30000,
        3 => 300000,
        _ => 0,
    }
}
pub fn busbar_unlock_tier(level: u8) -> u8 {
    match level {
        1 => 4,
        2 => 6,
        3 => 7,
        _ => 0,
    }
}
pub fn terminal_cap(tier: u8) -> Units {
    port_cap(tier, 4)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BusResult {
    pub granted: Vec<Units>,
    pub bus_used: Units,
    pub limit: BusLimit,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BusLimit {
    None,
    TerminalA,
    TerminalB,
    Bus,
}

pub fn bus_flow(a_terminal: Units, b_terminal: Units, bus: Units, demand: &[Units]) -> BusResult {
    let cap = a_terminal.min(b_terminal).min(bus);
    let mut bus_used = 0;
    let mut limit = BusLimit::None;
    let granted = demand
        .iter()
        .map(|&batch| {
            if batch <= cap - bus_used {
                bus_used += batch;
                batch
            } else {
                limit = if cap == a_terminal {
                    BusLimit::TerminalA
                } else if cap == b_terminal {
                    BusLimit::TerminalB
                } else {
                    BusLimit::Bus
                };
                0
            }
        })
        .collect();
    BusResult {
        granted,
        bus_used,
        limit,
    }
}
