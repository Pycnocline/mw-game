mod support;
use mw_coord::{coord, Coord};
use mw_pathfind::*;
use std::collections::{BTreeMap, BTreeSet};
use support::*;

fn random_grid(rng: &mut Dice, size: u32, layers: i32, times: u32) -> Grid2 {
    let mut g = Grid2::default();
    for z in 0..layers {
        for y in 0..size as i32 {
            for x in 0..size as i32 {
                if rng.next(6) > 0 {
                    g.install(
                        [coord(x), coord(y), coord(z)],
                        500 * (1 + rng.next(times)),
                        4 * (1 + rng.next(2)),
                    );
                }
            }
        }
    }
    g
}

#[test]
fn stopping_at_the_goal_keeps_every_route() {
    let (mut full, mut early) = (0, 0);
    for seed in 0..400 {
        let mut rng = Dice(seed);
        let mut g = random_grid(&mut rng, 10, 2, 1 + seed as u32 % 3);
        let mut choose = || {
            [
                rng.next(10) as Coord,
                rng.next(10) as Coord,
                rng.next(2) as Coord,
            ]
        };
        let (a, b) = (choose(), choose());
        let packet = 4 * (1 + rng.next(2));
        let expected = search(&g, a, packet).path(b);
        g.asked.set(0);
        assert_eq!(route_astar(&g, a, b, packet, 500), expected, "seed {seed}");
        full += g.asked.take();
        for promise in [500, 499, 1, 0] {
            g.promise = Some(promise);
            // A caller's own estimate never overrides the promise.
            for hint in [500, 9000] {
                g.asked.set(0);
                let found = route_astar(&g, a, b, packet, hint);
                assert_eq!(found, expected, "seed {seed}, promise {promise}");
            }
            if promise == 500 {
                early += g.asked.get();
            }
        }
    }
    assert!(early < full, "{early} of {full} cells");
}

#[test]
fn a_straight_route_leaves_the_rest_of_the_grid_alone() {
    let mut g = Grid2::default();
    for x in 0..200 {
        for y in 0..200 {
            g.install(c(x, y), 500, 4);
        }
    }
    g.promise = Some(500);
    let path = route_astar(&g, c(20, 100), c(60, 100), 4, 500).unwrap();
    assert_eq!(path.len(), 41);
    assert_eq!(g.asked.get(), 40);
}

#[test]
fn kept_routes_match_fresh_ones_through_random_edits() {
    let mut hits = 0;
    for seed in 0..6 {
        let mut r = Dice(900 + seed);
        let mut g = random_grid(&mut r, 34, 1, 2);
        g.promise = (seed % 2 == 0).then_some(500);
        let mut cache = RouteCache::new(12);
        for step in 0..200 {
            let at = c(r.next(34) as Coord, r.next(34) as Coord);
            match r.next(8) {
                0 => {
                    g.segments.remove(&at);
                    g.version += 1;
                    cache.invalidate(&[at]);
                }
                1 => {
                    g.install(at, 500 * (1 + r.next(2)), 4 * (1 + r.next(2)));
                    cache.invalidate(&[at]);
                }
                // An edit that nobody reported.
                2 if step % 50 == 0 => g.install(at, 500, 4),
                _ => {}
            }
            let from = c(3 + 25 * r.next(2) as Coord, 5);
            let to = c(from[0] + 3, 5 + 10 * r.next(4) as Coord);
            let packet = 4 * (1 + r.next(2));
            let kept = cache.route(&g, from, to, packet);
            assert_eq!(
                kept,
                route(&g, from, to, packet),
                "seed {seed}, step {step}"
            );
        }
        hits += cache.hits();
    }
    assert!(hits > 100, "{hits} hits");
}

#[test]
fn only_an_edit_near_the_searched_blocks_drops_a_route() {
    let mut g = Grid2::default();
    for x in 0..200 {
        g.install(c(x, 0), 500, 4);
    }
    g.promise = Some(500);
    let mut cache = RouteCache::new(4);
    let near = cache.route(&g, c(1, 0), c(9, 0), 4);
    g.install(c(150, 1), 500, 4);
    cache.invalidate(&[c(150, 1)]);
    assert_eq!(cache.route(&g, c(1, 0), c(9, 0), 4), near);
    assert_eq!(cache.hits(), 1);
    g.segments.remove(&c(5, 0));
    g.version += 1;
    cache.invalidate(&[c(5, 0)]);
    assert_eq!(cache.route(&g, c(1, 0), c(9, 0), 4), None);
    assert_eq!(cache.hits(), 1);
    g.install(c(5, 0), 500, 4);
    cache.invalidate(&[c(5, 0)]);
    assert_eq!(cache.route(&g, c(1, 0), c(9, 0), 4), near);
    let mut none = RouteCache::new(0);
    assert_eq!(none.route(&g, c(1, 0), c(9, 0), 4), near);
    assert_eq!(none.route(&g, c(1, 0), c(9, 0), 4), near);
    assert_eq!(none.hits(), 0);
}

type Edges = BTreeMap<u32, BTreeSet<u32>>;

/// Every simple path from the root over larger ids, without any pruning.
fn walk(edges: &Edges, path: &mut Vec<u32>, out: &mut Vec<Vec<u32>>) {
    for &v in &edges[path.last().unwrap()] {
        if v == path[0] {
            out.push(path.clone());
        } else if v > path[0] && !path.contains(&v) {
            path.push(v);
            walk(edges, path, out);
            path.pop();
        }
    }
}

#[test]
fn cycles_match_plain_enumeration_in_order() {
    let mut total = 0;
    for seed in 0..600 {
        let mut r = Dice(seed);
        let nodes = 2 + r.next(6);
        let mut g = TunnelGraph::new();
        let mut edges = Edges::new();
        for v in 0..nodes {
            g.add_node(v);
            edges.insert(v, BTreeSet::new());
        }
        for _ in 0..r.next(nodes * 4) {
            let (a, b) = (r.next(nodes), r.next(nodes));
            if g.restore_edge(a, b).is_ok() {
                edges.get_mut(&a).unwrap().insert(b);
            }
        }
        let mut expected = Vec::new();
        for root in 0..nodes {
            walk(&edges, &mut vec![root], &mut expected);
        }
        total += expected.len();
        assert_eq!(g.find_cycles(), expected, "seed {seed}");
    }
    assert!(total > 2000, "{total} cycles");
}
