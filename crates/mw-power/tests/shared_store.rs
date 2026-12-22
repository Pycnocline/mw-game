//! 多端口储能（Issue 1861）：几个口共用一份存量，口之间不导通。
//!
//! 手算（储能 1000 单位 = 1,000,000 毫单位，漏电 2 单位/秒，端口 2 档 2 宽 = 180/秒；
//! 毫单位每毫秒与单位每秒同值）：
//! - 甲网：免费电源 100 接甲口；乙网：60 的负载接乙口；两网之间没有电缆。
//!   开局存量 0，负载等待，甲口充 100。有负载在等且存量低于 180，只推进 1 毫秒：
//!   0 + 100 - 2 = 98。此后乙口供出 60，甲口仍充 100，每毫秒净增 38。
//!   走到第 1001 毫秒：98 + 1000×38 = 38,098。
//! - 电源停出：每毫秒减 62，38,098 / 62 = 614 毫秒后剩 30，不够 60，负载重新等待。
//! - 整台上限 180：两个乙侧口各接 100 的负载，只批一个；两个甲侧口各接 180 的电源，
//!   合计只充 180。
mod common;
use common::*;
use mw_power::*;

const CAP: u64 = 1000;

fn grid(nodes: usize, sources: Vec<Source>, ports: &[usize], leak: Power) -> Grid {
    let mut grid = Grid::new(GridSpec {
        nodes,
        links: vec![],
        sources,
        stores: vec![store(ports[0], 2, 2, CAP, leak, ChargeMode::Any)],
    });
    for (k, &node) in ports.iter().enumerate().skip(1) {
        grid.add_store_port(0, port(node, 2, 2, 20 + k as u32));
    }
    for i in 0..grid.spec().sources.len() {
        grid.set_free_output(i, grid.spec().sources[i].max_output);
    }
    grid
}

fn ask(id: usize, node: usize, demand: Power) -> LoadReq {
    load(id, node, 2, 2, demand)
}

fn sum(flows: &[Power]) -> Power {
    flows.iter().sum()
}

#[test]
fn energy_charged_on_one_grid_leaves_on_the_other() {
    let mut g = grid(2, vec![free(0, 2, 2, 0, 0, 100)], &[0, 1], 2);
    let loads = [ask(0, 1, 60)];
    let first = agreed(&g, &loads);
    assert_eq!(granted(&first), [0]);
    assert_eq!(first.store_in, [100, 0]);
    assert_eq!(g.next_event_ms(&first), Some(1));
    g.advance(&first, 1);
    assert_eq!((g.stored(0), g.stored(1)), (98, 98));
    let on = run(&mut g, &loads, 1, 1001);
    assert_eq!(granted(&on), [60]);
    assert_eq!(
        (on.store_in.clone(), on.store_out.clone()),
        (vec![100, 0], vec![0, 60])
    );
    assert_eq!(g.stored(1), 38_098);
    g.set_free_output(0, 0);
    let dark = agreed(&g, &loads);
    assert_eq!(g.next_event_ms(&dark), Some(614));
    g.advance(&dark, 614);
    assert_eq!(g.stored(0), 30);
    assert_eq!(granted(&agreed(&g, &loads)), [0]);
}

// 同样的场景按不同切法推进，存量一致。
#[test]
fn cross_grid_charge_does_not_depend_on_how_time_is_cut() {
    let loads = [ask(0, 1, 60)];
    let at = |step: u64| {
        let mut g = grid(2, vec![free(0, 2, 2, 0, 0, 100)], &[0, 1], 2);
        let mut t = 0;
        while t < 1001 {
            run(&mut g, &loads, t, (t + step).min(1001));
            t = (t + step).min(1001);
        }
        g.stored(0)
    };
    assert_eq!([at(1001), at(50), at(7), at(1)], [38_098; 4]);
}

#[test]
fn the_power_limit_is_the_whole_device() {
    let mut g = grid(2, vec![], &[0, 1], 0);
    g.set_stored(1, 500_000);
    let out = agreed(&g, &[ask(0, 0, 100), ask(1, 1, 100), ask(2, 1, 80)]);
    assert_eq!(granted(&out), [100, 0, 80]);
    assert_eq!(out.store_out, [100, 80]);

    let sources = vec![free(0, 2, 2, 0, 0, 180), free(1, 2, 2, 1, 0, 180)];
    let g = grid(2, sources, &[0, 1], 0);
    assert_eq!(sum(&agreed(&g, &[]).store_in), 180);
}

#[test]
fn ports_on_one_grid_change_neither_capacity_nor_leak() {
    let run_with = |ports: &[usize]| {
        let mut g = grid(1, vec![free(0, 2, 2, 0, 0, 180)], ports, 3);
        let full = run(&mut g, &[], 0, 10_000);
        let charged = g.stored(0);
        g.set_free_output(0, 0);
        let loads = [ask(0, 0, 50), ask(1, 0, 90), ask(2, 0, 50)];
        let out = agreed(&g, &loads);
        g.advance(&out, 1000);
        (
            charged,
            sum(&full.store_in),
            granted(&out),
            sum(&out.store_out),
            g.stored(0),
        )
    };
    let one = run_with(&[0]);
    // 180 充、3 漏：第 5649 毫秒到 999,873，下一毫秒只补空位 127，再漏 3。
    assert_eq!(one.0, 999_997);
    assert_eq!(one, run_with(&[0, 0]));
    assert_eq!(one, run_with(&[0, 0, 0, 0]));
}

#[test]
fn retiring_returns_the_stock_once_and_takes_every_port_off() {
    let mut g = grid(2, vec![], &[0, 1], 0);
    g.set_stored(1, 700);
    assert_eq!(g.stored(0), 700);
    assert_eq!(g.retire_store(1), 0);
    assert_eq!((g.stored(0), g.stored(1)), (700, 0));
    let second = g.add_store_port(0, port(1, 2, 2, 30));
    assert_eq!(g.stored(second), 700);
    assert_eq!(g.retire_store(0), 700);
    assert_eq!(g.stored(second), 0);
    assert_eq!(g.spec().stores[second].port.node, usize::MAX);
}

struct Dice(u64);
impl Dice {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
        (self.0 >> 24) % n
    }
}

// 随机电网：两台多端口储能和一台单端口储能。逐次核对整台限额、存量守恒和漏电只算一次。
#[test]
fn random_grids_conserve_energy_and_respect_the_device_limit() {
    for seed in 0..3000 {
        let mut r = Dice(seed);
        let nodes = 2 + r.below(8) as usize;
        let mut links = Vec::new();
        for b in 1..nodes {
            if r.below(3) != 0 {
                links.push(cable(r.below(b as u64) as usize, b, 0, 1 + r.below(30)));
            }
        }
        let at = |r: &mut Dice| r.below(nodes as u64) as usize;
        let sources = (0..3)
            .map(|i| free(at(&mut r), 0, 4, i, r.below(4) as u8, r.below(40)))
            .collect();
        let stores = (0..3)
            .map(|_| {
                store(
                    at(&mut r),
                    0,
                    1 + r.below(3) as u8,
                    1,
                    r.below(3),
                    ChargeMode::Any,
                )
            })
            .collect();
        let mut g = Grid::new(GridSpec {
            nodes,
            links,
            sources,
            stores,
        });
        for i in 0..3 {
            g.set_free_output(i, g.spec().sources[i].max_output);
        }
        for slot in 0..2 {
            for _ in 0..1 + r.below(3) {
                g.add_store_port(slot, port(at(&mut r), 0, 1 + r.below(3) as u8, 9));
            }
        }
        for slot in 0..3 {
            g.set_stored(slot, r.below(60));
        }
        let loads: Vec<_> = (0..6)
            .map(|j| load(j, at(&mut r), 0, 4, 1 + r.below(25)))
            .collect();
        for _ in 0..8 {
            let a = g.dispatch(&loads);
            let given: Power = a.loads.iter().map(|l| l.granted).sum();
            assert_eq!(
                sum(&a.source_out) + sum(&a.store_out),
                given + sum(&a.store_in),
                "seed {seed}"
            );
            let dt = g.next_event_ms(&a).unwrap_or(5).min(5);
            let before: Vec<_> = (0..3).map(|s| g.stored(s)).collect();
            let mut expected = Vec::new();
            for (slot, &held) in before.iter().enumerate() {
                let spec = g.spec();
                let of = |i: &usize| spec.stores[*i].shared.unwrap_or(*i) == slot;
                let ids: Vec<_> = (0..spec.stores.len()).filter(of).collect();
                let out: Power = ids.iter().map(|&i| a.store_out[i]).sum();
                let fill: Power = ids.iter().map(|&i| a.store_in[i]).sum();
                let primary = spec.stores[slot];
                let limit = primary.port.capacity();
                assert!(out <= held.min(limit), "seed {seed} out {out}");
                assert!(fill <= (primary.capacity - held).min(limit), "seed {seed}");
                for &i in &ids {
                    assert!(a.store_out[i] <= spec.stores[i].port.capacity());
                    assert!(a.store_in[i] <= spec.stores[i].port.capacity());
                }
                expected.push(
                    (held + fill * dt)
                        .saturating_sub((out + primary.leak) * dt)
                        .min(primary.capacity),
                );
            }
            g.advance(&a, dt);
            let after: Vec<_> = (0..3).map(|s| g.stored(s)).collect();
            assert_eq!(after, expected, "seed {seed}");
            for (i, s) in g.spec().stores.iter().enumerate() {
                assert_eq!(g.stored(i), g.stored(s.shared.unwrap_or(i)));
            }
        }
    }
}
