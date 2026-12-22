//! 多端口储能的随机对照：`check_allocation` 独立核对整台限额，获电结果与总充放对照 `FlowAllocator`。
#[allow(dead_code)]
mod common;
use common::*;
use mw_power::*;
use mw_power_opt::*;

struct Dice(u64);
impl Dice {
    fn next(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
        ((self.0 >> 24) % 10_000) as usize % n
    }
}

// 多端口储能：独立核对整台限额，并与参考分配器对照获电结果和发电量。
#[test]
fn grids_with_multi_port_stores_stay_within_the_device_limit() {
    for seed in 0..2000 {
        let mut r = Dice(seed);
        let n = 3 + r.next(4);
        let mut spec = GridSpec {
            nodes: n,
            ..GridSpec::default()
        };
        for b in 1..n {
            if r.next(3) != 0 {
                spec.links.push(cable(r.next(b), b, r.next(40) as u64));
            }
        }
        for _ in 0..2 {
            spec.sources
                .push(free(r.next(n), r.next(3) as u8, r.next(60) as u64));
        }
        spec.stores.push(store(r.next(n), ChargeMode::Any));
        let mut g = Grid::new(spec);
        for _ in 0..1 + r.next(3) {
            let at = r.next(n);
            g.add_store_port(0, port(at, 20));
        }
        g.set_stored(0, r.next(60) as u64);
        let loads: Vec<_> = (0..5)
            .map(|j| load(j, r.next(n), 1 + r.next(25) as u64))
            .collect();
        let i = input(&g, &loads);
        let reference = FlowAllocator.allocate(&i);
        let actual = check(&i, Options::default()).allocation;
        assert_eq!(grants(&actual), grants(&reference), "seed {seed}");
        assert_eq!(actual.source_out, reference.source_out, "seed {seed}");
        let total = |v: &[u64]| v.iter().sum::<u64>();
        assert_eq!(total(&actual.store_out), total(&reference.store_out));
        assert_eq!(total(&actual.store_in), total(&reference.store_in));
    }
}
