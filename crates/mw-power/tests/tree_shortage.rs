//! 缺电的深树：只剩一路供给时的缓存结果和充电的提前停，都要与通用求解器一致。
#[allow(dead_code)]
mod common;
use common::*;
use mw_power::*;

struct Serial;

impl PageExecutor for Serial {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        size: usize,
        f: F,
    ) {
        for (i, page) in data.chunks_mut(size).enumerate() {
            f(i * size, page);
        }
    }
}

// A few small supplies, mostly-wide cables with some narrow or dead ones, and
// more demand than supply, so one supply is left while loads keep asking.
fn scarce(seed: u64) -> (Grid, Vec<LoadReq>) {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut roll = move |n: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % n
    };
    let nodes = 70 + roll(60) as usize;
    let mut links = Vec::new();
    for i in 1..nodes {
        // Mostly a trunk, with branches; rarely a second component.
        let parent = match roll(10) {
            0 => roll(i as u64) as usize,
            1 if i < 4 => continue,
            _ => i - 1,
        };
        let capacity = if roll(5) == 0 { roll(12) } else { 1000 };
        links.push(cable(i, parent, 0, capacity));
    }
    // At least 64 sources keep the tree plan; all but a few are idle.
    let sources: Vec<_> = (0..64)
        .map(|k| {
            let node = roll(nodes as u64) as usize;
            free(node, 0, 4, k, roll(3) as u8, 20)
        })
        .collect();
    let mut stores = Vec::new();
    for _ in 0..roll(6) {
        let mode = [ChargeMode::Any, ChargeMode::FreeOnly][roll(2) as usize];
        stores.push(store(roll(nodes as u64) as usize, 0, 4, 500, 0, mode));
    }
    let loads = (0..10 + roll(60) as usize)
        .map(|i| load(i, roll(nodes as u64) as usize, 0, 4, 1 + roll(9)))
        .collect();
    let count = stores.len();
    let mut grid = Grid::new(GridSpec {
        nodes,
        links,
        sources,
        stores,
    });
    for i in 0..64 {
        grid.set_free_output(i, 0);
    }
    for _ in 0..1 + roll(4) {
        grid.set_free_output(roll(64) as usize, roll(30));
    }
    for i in 0..count {
        grid.set_stored(i, roll(3) * roll(600));
    }
    (grid, loads)
}

#[test]
fn scarce_supply_on_trees_matches_the_full_solver() {
    for seed in 0..3000 {
        let (grid, loads) = scarce(seed);
        let got = ScheduledFlow::default().allocate(&grid, &FlowAllocator, &loads, &Serial);
        let expected = FlowAllocator.allocate(&grid.allocation_input(&loads));
        assert_eq!(got, expected, "seed {seed}");
    }
}
