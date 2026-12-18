//! Independent small-grid oracle. Try every subset of whole loads and
//! every integer direction and magnitude on each cable. No path search.

use super::*;

struct Oracle<'a> {
    spec: &'a GridSpec,
    actual: &'a Allocation,
    best: [Power; 5],
    reproduced: bool,
}

impl Oracle<'_> {
    fn enumerate(&mut self, index: usize, balance: [i32; 4], grants: [Power; 3], matches: bool) {
        if let Some(link) = self.spec.links.get(index) {
            let cap = link.capacity as i32;
            for amount in -cap..=cap {
                let mut next = balance;
                next[link.a] += amount;
                next[link.b] -= amount;
                self.enumerate(
                    index + 1,
                    next,
                    grants,
                    matches && amount.unsigned_abs() as Power == self.actual.link_used[index],
                );
            }
            return;
        }
        // Only nodes 0 and 1 can generate. Positive balance means local
        // demand plus net exports, which must equal local generation.
        if balance[2] != 0 || balance[3] != 0 {
            return;
        }
        for (i, source) in self.spec.sources.iter().enumerate() {
            if !(0..=source.max_output as i32).contains(&balance[i]) {
                return;
            }
        }
        let sources = [balance[0] as Power, balance[1] as Power];
        self.best = self.best.max(score(self.spec, grants, sources));
        if matches
            && sources == self.actual.source_out[..]
            && grants
                .iter()
                .zip(&self.actual.loads)
                .all(|(&n, l)| n == l.granted)
        {
            self.reproduced = true;
        }
    }
}

// Compare loads first, then outputs in supply order. Equal priorities
// prefer the lower source index.
fn score(spec: &GridSpec, grants: [Power; 3], mut sources: [Power; 2]) -> [Power; 5] {
    if spec.sources[1].priority < spec.sources[0].priority {
        sources.swap(0, 1);
    }
    [grants[0], grants[1], grants[2], sources[0], sources[1]]
}

#[test]
fn fixed_seed_grids_match_exhaustive_priority_and_conservation() {
    let mut seed = 0xcafe_0123_u32;
    let mut next = |n: u32| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 10) % n
    };
    for case in 0..512 {
        let mut spec = GridSpec {
            nodes: 4,
            ..Default::default()
        };
        for a in 0..4 {
            for b in a + 1..4 {
                let cap = Power::from(next(3));
                if cap > 0 {
                    spec.links.push(cable(a, b, 1, cap));
                }
            }
        }
        for i in 0..2 {
            spec.sources
                .push(free(i, 1, 1, i as u32, next(3) as u8, Power::from(next(4))));
        }
        let mut grid = Grid::new(spec);
        for i in 0..2 {
            grid.set_free_output(i, 3);
        }
        let loads: [_; 3] =
            std::array::from_fn(|i| load(i, next(4) as usize, 1, 1, 1 + Power::from(next(4))));
        let actual = grid.dispatch(&loads);
        assert_eq!(actual, grid.allocate(&FlowAllocator, &loads));
        let mut oracle = Oracle {
            spec: grid.spec(),
            actual: &actual,
            best: [0; 5],
            reproduced: false,
        };
        for mask in 0..8 {
            let mut balance = [0; 4];
            let grants = std::array::from_fn(|i| {
                let n = if mask & (1 << i) == 0 {
                    0
                } else {
                    loads[i].demand
                };
                balance[loads[i].port.node] += n as i32;
                n
            });
            oracle.enumerate(0, balance, grants, true);
        }
        let actual_score = score(
            grid.spec(),
            granted(&actual).try_into().unwrap(),
            actual.source_out.as_slice().try_into().unwrap(),
        );
        assert_eq!(actual_score, oracle.best, "case {case}: {grid:?} {loads:?}");
        assert!(oracle.reproduced, "case {case}: impossible cable occupancy");
    }
}
