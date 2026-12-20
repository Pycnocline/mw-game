#![allow(dead_code)]

use mw_machine::*;
use mw_power::*;

pub const ORE: ItemId = 1;
pub const PLATE: ItemId = 2;
pub const DUST: ItemId = 3;
pub const STONE: ItemId = 4;
pub const UNIT: Energy = 1000;

pub fn port(node: usize, seq: u32) -> Port {
    Port {
        node,
        tier: 0,
        width: 4,
        seq,
    }
}

pub fn source(avail: Power) -> Source {
    let port = Port {
        node: 0,
        tier: 3,
        width: 4,
        seq: 0,
    };
    Source {
        port,
        kind: SourceKind::Free,
        priority: 1,
        max_output: avail,
    }
}

pub fn plant(avail: Power) -> Plant {
    let mut spec = GridSpec {
        nodes: 1,
        ..Default::default()
    };
    spec.sources.push(source(avail));
    let mut grid = Grid::new(spec);
    grid.set_free_output(0, avail);
    Plant::new(grid, Box::new(GreedyAllocator))
}

pub fn machine(tier: u8, slots: usize, seq: u32, out_cap: u32) -> Machine {
    Machine::new(
        tier,
        slots,
        port(0, 1 + seq),
        Inventory::new(100_000),
        Inventory::new(out_cap),
    )
}

pub fn stamp() -> Recipe {
    Recipe {
        id: 1,
        min_tier: 0,
        inputs: vec![(ORE, 100)],
        outputs: vec![(PLATE, 100)],
        fluids: Default::default(),
        modes: vec![
            Mode {
                duration_ms: 10_000,
                power: 20,
            },
            Mode {
                duration_ms: 6_000,
                power: 40,
            },
        ],
    }
}

pub fn run_order(avail: Power, slots: usize, mode: usize) -> (Plant, Vec<u64>) {
    let mut p = plant(avail);
    let mut m = machine(3, slots, 0, 1_000_000);
    m.input.insert(ORE, 100_000);
    m.set_order(stamp(), 10, mode).unwrap();
    p.add_machine(m);
    let mut done_at = vec![];
    for t in (1..=200).map(|s| s * 1000) {
        p.advance_to(t).unwrap();
        if p.machine(0).output.count(PLATE) >= 100 && done_at.is_empty() {
            done_at.push(t);
        }
        if p.machine(0).output.count(PLATE) == 1000 {
            done_at.push(t);
            break;
        }
    }
    (p, done_at)
}

pub struct ReversePages;
impl PageExecutor for ReversePages {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        size: usize,
        f: F,
    ) {
        for (i, page) in data.chunks_mut(size).enumerate().rev() {
            f(i * size, page);
        }
    }
}

// 不声明任何专用路径支持，直接按逐负载残量搜索核对出力、线路和授权。
pub struct EventAllocator;
impl Allocator for EventAllocator {
    fn allocate(&self, input: &AllocInput) -> Allocation {
        FlowAllocator.allocate(input)
    }
}
