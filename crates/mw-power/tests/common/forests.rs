//! Random wiring forests with many sources, and their changing supply.
#![allow(dead_code)] // 每个测试文件只用到其中几项。
use super::*;

pub struct Serial;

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

pub struct Rng(pub u64);

impl Rng {
    pub fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
    pub fn pick(&mut self, n: usize) -> usize {
        self.below(n as u64) as usize
    }
}

/// A forest whose nodes mostly continue the last run, with shuffled node numbers
/// and link order and few distinct capacities, so equal bottlenecks are common.
pub fn forest(rng: &mut Rng) -> Grid {
    let nodes = 220 + rng.pick(200);
    let mut name: Vec<usize> = (0..nodes).collect();
    for i in (1..nodes).rev() {
        name.swap(i, rng.pick(i + 1));
    }
    let mut links = Vec::new();
    for at in 1..nodes {
        if rng.below(60) == 0 {
            continue;
        }
        let parent = match rng.below(8) {
            0 => rng.pick(at),
            _ => at - 1,
        };
        let capacity = match rng.below(12) {
            0 => 0,
            1 => Power::MAX,
            n => 6 + 6 * (n % 4),
        };
        let (a, b) = (name[at], name[parent]);
        let (a, b) = if rng.below(2) == 0 { (a, b) } else { (b, a) };
        let slot = rng.pick(links.len() + 1);
        links.insert(slot, cable(a, b, 0, capacity));
    }
    let sources = (0..64 + rng.pick(30))
        .map(|i| {
            let (node, priority) = (rng.pick(nodes), rng.below(3) as u8);
            let mut s = free(node, 0, 4, i as u32, priority, 3 + rng.below(12));
            if rng.below(3) == 0 {
                s.kind = SourceKind::Fuel;
            }
            s
        })
        .collect();
    let stores = (0..rng.pick(4))
        .map(|_| {
            let mode = [ChargeMode::Any, ChargeMode::FreeOnly][rng.pick(2)];
            store(rng.pick(nodes), 0, 4, 1 + rng.below(3), 0, mode)
        })
        .collect();
    Grid::new(GridSpec {
        nodes,
        links,
        sources,
        stores,
    })
}

pub fn refill(rng: &mut Rng, grid: &mut Grid) {
    for i in 0..grid.spec().sources.len() {
        let on = rng.below(5) != 0;
        if grid.spec().sources[i].kind == SourceKind::Fuel {
            grid.add_fuel(i, if on { 50_000 } else { 0 });
        } else {
            grid.set_free_output(i, if on { 3 + rng.below(12) } else { 0 });
        }
    }
    for i in 0..grid.spec().stores.len() {
        let full = grid.spec().stores[i].capacity;
        grid.set_stored(i, rng.below(3) * full / 2);
    }
}
