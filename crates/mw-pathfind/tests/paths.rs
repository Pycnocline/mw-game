mod support;
use mw_coord::Coord;
use mw_logistics::route::{FastestPath, Router, ShortestPath};
use mw_pathfind::*;
use support::*;

#[test]
fn signed_coordinates_zero_service_and_packet_filter() {
    let mut g = Grid2::default();
    let a = c(0, 0);
    let b = c(4, 0);
    for x in 0..=4 {
        g.install(c(x, 0), 1000, 8)
    }
    assert_eq!(search(&g, a, 1).time(b), Some(5000));
    for x in 0..=4 {
        g.install(c(x, 1), 500, 8)
    }
    g.install(a, 500, 8);
    g.install(b, 500, 8);
    let t = search(&g, a, 8);
    assert_eq!(t.time(b), Some(3500));
    assert_eq!(t.path(b).unwrap().len(), 7);
    g.install(c(2, 1), 500, 2);
    assert_eq!(route(&g, a, b, 8).unwrap().len(), 5);
    g.install(c(2, 0), 0, 8);
    assert_eq!(route(&g, a, b, 8), None);
    assert_eq!(route(&g, a, a, 1), Some(vec![a]));
    assert_eq!(route(&g, a, a, 9), None);
    g.install(c(2, 1), 500, 4);
    assert_eq!(route(&g, a, b, 4).unwrap().len(), 7);
}
#[test]
fn ties_and_rerouting_are_stable() {
    let mut g = Grid2::default();
    for x in 0..=1 {
        for y in 0..=1 {
            g.install(c(x, y), 10, 4)
        }
    }
    for k in 0..12 {
        g.shuffle = k;
        assert_eq!(
            route(&g, c(0, 0), c(1, 1), 4),
            Some(vec![c(0, 0), c(0, 1), c(1, 1)])
        );
        assert_eq!(
            nearest_accepting(&g, c(0, 0), 4, &|at| at != c(0, 0))
                .unwrap()
                .0,
            c(0, 1)
        );
        assert!(nearest_accepting(&g, c(0, 0), 4, &|_| false).is_none());
    }
}

#[test]
fn astar_keeps_nonlocal_shortcuts_even_with_overestimated_heuristic() {
    struct Sparse;
    impl Graph for Sparse {
        fn neighbors(&self, at: Cell, out: &mut Vec<Cell>) {
            match at[0] {
                0 => out.extend([c(Coord::MIN, 0), c(1, 0)]),
                1 => out.push(c(2, 0)),
                2 | Coord::MIN => out.push(c(3, 0)),
                _ => {}
            }
        }
        fn service_ms(&self, _: Cell) -> Option<u32> {
            Some(1)
        }
    }
    assert_eq!(
        route_astar(&Sparse, c(0, 0), c(3, 0), 1, u32::MAX),
        Some(vec![c(0, 0), c(Coord::MIN, 0), c(3, 0)])
    );
}

#[test]
fn thousand_seed_graphs_match_reference_and_ignore_neighbor_order() {
    for seed in 0..1000 {
        let mut rng = Dice(seed);
        let mut g = Grid2::default();
        for z in 0..2 {
            for y in 0..8 {
                for x in 0..8 {
                    if rng.next(6) > 0 {
                        g.install([x, y, z], 500 * (1 + rng.next(2)), 4 * (1 + rng.next(2)));
                    }
                }
            }
        }
        let mut choose = || {
            [
                rng.next(8) as Coord,
                rng.next(8) as Coord,
                rng.next(2) as Coord,
            ]
        };
        let (a, b) = (choose(), choose());
        let packet = 4 * (1 + rng.next(2));
        let reference = FastestPath {
            segments: &g.segments,
            packet,
        }
        .route(&g, a, b);
        let t = search(&g, a, packet);
        let expected = reference.as_ref().map(|path| {
            path.iter()
                .map(|at| u64::from(g.segments[at].service_ms))
                .sum::<u64>()
        });
        assert_eq!(t.path(b), reference, "seed {seed}");
        assert_eq!(t.time(b), expected);
        g.shuffle = 1 + rng.next(11) as usize;
        assert_eq!(route(&g, a, b, packet), reference);
        assert_eq!(route_astar(&g, a, b, packet, 500), reference);
        for s in g.segments.values_mut() {
            s.service_ms = 1000;
            s.packet = 8
        }
        if g.segments.contains_key(&a) && g.segments.contains_key(&b) {
            let shortest = ShortestPath.route(&g, a, b);
            assert_eq!(route(&g, a, b, packet), shortest);
        }
    }
}

// Enumerate simple paths independently. Positive times mean no optimal
// path repeats a cell. The accumulated tuple provides the full tie break.
fn walk(
    g: &Grid2,
    path: &mut Vec<Cell>,
    time: u64,
    goal: Cell,
    best: &mut Option<(u64, Vec<Cell>)>,
) {
    let at = *path.last().unwrap();
    if at == goal {
        let candidate = (time, path.clone());
        if best.as_ref().is_none_or(|x| x > &candidate) {
            *best = Some(candidate)
        }
        return;
    }
    if best.as_ref().is_some_and(|x| x.0 <= time) {
        return;
    }
    let mut next = Vec::new();
    g.neighbors(at, &mut next);
    for n in next {
        if path.contains(&n) {
            continue;
        }
        path.push(n);
        walk(
            g,
            path,
            time + u64::from(g.segments[&n].service_ms),
            goal,
            best,
        );
        path.pop();
    }
}
#[test]
fn all_simple_paths_four_by_four() {
    for seed in 0..64 {
        let mut rng = Dice(seed);
        let mut g = Grid2::default();
        for x in 0..4 {
            for y in 0..4 {
                g.install(c(x, y), 1 + rng.next(4), 8)
            }
        }
        let (start, end) = (c(0, 0), c(3, 3));
        let mut best = None;
        walk(
            &g,
            &mut vec![start],
            g.segments[&start].service_ms.into(),
            end,
            &mut best,
        );
        let t = search(&g, start, 1);
        assert_eq!(t.time(end).zip(t.path(end)), best);
    }
}
