pub mod forests;

use mw_power::*;

pub fn port(node: usize, tier: u8, width: u8, seq: u32) -> Port {
    Port {
        node,
        tier,
        width,
        seq,
    }
}

pub fn cable(a: usize, b: usize, rated_tier: u8, capacity: Power) -> Link {
    Link {
        a,
        b,
        kind: LinkKind::Cable { rated_tier },
        capacity,
    }
}

pub fn free(node: usize, tier: u8, width: u8, seq: u32, priority: u8, max: Power) -> Source {
    Source {
        port: port(node, tier, width, seq),
        kind: SourceKind::Free,
        priority,
        max_output: max,
    }
}

pub fn load(id: usize, node: usize, tier: u8, width: u8, demand: Power) -> LoadReq {
    LoadReq {
        id,
        port: port(node, tier, width, 100 + id as u32),
        min_tier: tier,
        demand,
    }
}

pub fn store(
    node: usize,
    tier: u8,
    width: u8,
    capacity_units: u64,
    leak: Power,
    charge: ChargeMode,
) -> Store {
    Store {
        port: port(node, tier, width, 9),
        capacity: capacity_units * 1000,
        leak,
        charge,
        priority: 2,
        shared: None,
    }
}

/// Step like a driver: stop at every event, never skip one.
pub fn run(grid: &mut Grid, loads: &[LoadReq], from: u64, to: u64) -> Allocation {
    let mut t = from;
    loop {
        let alloc = agreed(grid, loads);
        let dt = grid.next_event_ms(&alloc).map_or(to - t, |e| e.min(to - t));
        if dt == 0 {
            return alloc;
        }
        grid.advance(&alloc, dt);
        t += dt;
        if t == to {
            return agreed(grid, loads);
        }
    }
}

pub fn granted(a: &Allocation) -> Vec<Power> {
    a.loads.iter().map(|l| l.granted).collect()
}

/// On these simple acceptance fixtures both strategies must agree exactly,
/// including wait reasons, charge and link occupancy.
pub fn agreed(grid: &Grid, loads: &[LoadReq]) -> Allocation {
    let flow = grid.dispatch(loads);
    assert_eq!(flow, grid.allocate(&GreedyAllocator, loads));
    flow
}
