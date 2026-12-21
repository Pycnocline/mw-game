//! One-way valves: power crosses only from side `a` to side `b`, up to the valve's capacity,
//! and flows around a valve through other cables when it can. Hand-derived whole units.

#[allow(dead_code)]
mod common;

use common::*;
use mw_power::*;

fn diode(a: usize, b: usize, capacity: Power) -> Link {
    Link {
        a,
        b,
        kind: LinkKind::Diode,
        capacity,
    }
}

fn spec(source_at: usize, links: Vec<Link>, nodes: usize) -> Grid {
    let mut spec = GridSpec {
        nodes,
        links,
        ..Default::default()
    };
    spec.sources.push(free(source_at, 1, 4, 0, 1, 100));
    let mut grid = Grid::new(spec);
    grid.set_free_output(0, 100);
    grid
}

#[test]
fn power_crosses_a_valve_forward_up_to_its_capacity() {
    let grid = spec(0, vec![diode(0, 1, 60)], 2);
    // 40 单位过阀；两个各 40 的负载共 80，阀只有 60，第二个等线路。
    let a = agreed(&grid, &[load(0, 1, 1, 2, 40)]);
    assert_eq!((granted(&a), a.link_used[0]), (vec![40], 40));
    let a = agreed(&grid, &[load(0, 1, 1, 2, 40), load(1, 1, 1, 2, 40)]);
    assert_eq!((granted(&a), a.link_used[0]), (vec![40, 0], 40));
    assert_eq!(a.loads[1].wait, Wait::Link(0));
}

#[test]
fn power_does_not_cross_a_valve_backwards() {
    let grid = spec(1, vec![diode(0, 1, 60)], 2);
    let a = agreed(&grid, &[load(0, 0, 1, 2, 40)]);
    assert_eq!((granted(&a), a.link_used[0]), (vec![0], 0));
}

#[test]
fn power_goes_around_a_valve_that_points_the_wrong_way() {
    // 源在 1，阀 0→1 挡住 1→0；负载在 0 只能走 1→2→0 两根线，各用 40，阀不用。
    let links = vec![diode(0, 1, 60), cable(1, 2, 1, 60), cable(2, 0, 1, 60)];
    let grid = spec(1, links, 3);
    let a = agreed(&grid, &[load(0, 0, 1, 2, 40)]);
    assert_eq!(granted(&a), [40]);
    assert_eq!(a.link_used, [0, 40, 40]);
}
