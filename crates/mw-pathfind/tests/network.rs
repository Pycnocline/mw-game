mod support;
use mw_coord::Coord;
use mw_pathfind::*;
use std::hint::black_box;
use std::time::Instant;
use support::*;

#[test]
fn destination_order_filters_and_reserved_limit() {
    let mut g = Grid2::default();
    for x in -2..=2 {
        g.install(c(x, 0), 100, 4)
    }
    for y in 1..=4 {
        g.install(c(0, y), 1, 4)
    }
    let accepts = |v: Cell| [c(-2, 0), c(2, 0), c(0, 4)].contains(&v);
    let blocks = [Block {
        cell: c(1, 0),
        item: Some(7),
    }];
    let list = DestList::new(&g, c(0, 0), &accepts, &blocks, 2);
    assert_eq!(
        list.entries,
        [
            Dest {
                cell: c(-2, 0),
                hops: 2
            },
            Dest {
                cell: c(2, 0),
                hops: 2
            },
            Dest {
                cell: c(0, 4),
                hops: 4
            }
        ]
    );
    assert!(!list.stale_after(g.version));
    assert!(list.stale_after(g.version + 1));
    let filtered = destinations(&g, c(0, 0), &accepts, &blocks, 7);
    assert_eq!(filtered, [list.entries[0], list.entries[2]]);
    let mut q = Quota::default();
    assert!(!q.reserve(3, 7, 8, 6, 4));
    assert!(q.reserve(3, 7, 8, 0, 4));
    assert!(!q.reserve(3, 7, 8, 2, 4));
    assert!(q.reserve(3, 8, 8, 2, 4));
    assert!(!q.release(3, 7, 8));
    assert!(q.release(3, 7, 4));
    assert_eq!(q.committed(3, 7), 0);
    let mut rotor = Rotor::default();
    for expected in [0, 1, 2, 0] {
        assert_eq!(rotor.pick(3, &|_| true), Some(expected))
    }
    assert_eq!(rotor.pick(3, &|i| i != 1), Some(2));
    assert_eq!(rotor.next, 0);
}
#[test]
fn component_joins_splits_service_and_packet_edits() {
    let mut g = Grid2::default();
    for x in [0, 1, 2, 4, 5] {
        g.install(c(x, 0), 10, 8)
    }
    let cells = [c(5, 0), c(4, 0), c(0, 0), c(1, 0), c(2, 0)];
    let ids = components(&g, &cells);
    assert_eq!(ids.iter().map(|v| v.1).collect::<Vec<_>>(), [0, 0, 0, 1, 1]);
    let mut cache = RouteCache::new(5);
    cache.tree(&g, c(0, 0), 1);
    cache.tree(&g, c(4, 0), 1);
    g.install(c(1, 0), 20, 8);
    cache.invalidate(&[c(1, 0)]);
    assert_eq!(cache.tree(&g, c(0, 0), 1).time(c(2, 0)), Some(40));
    cache.tree(&g, c(4, 0), 1);
    assert_eq!(cache.hits(), 1);
    g.install(c(3, 0), 10, 2);
    cache.invalidate(&[c(3, 0)]);
    assert_eq!(cache.tree(&g, c(4, 0), 1).time(c(0, 0)), Some(60));
    assert_eq!(cache.tree(&g, c(4, 0), 4).time(c(0, 0)), None);
    g.segments.remove(&c(3, 0));
    g.version += 1;
    cache.invalidate(&[c(3, 0)]);
    assert_eq!(cache.tree(&g, c(4, 0), 1).time(c(0, 0)), None);
    g.install(c(3, 0), 1, 8);
    assert_eq!(cache.tree(&g, c(4, 0), 1).time(c(0, 0)), Some(51));
}
#[test]
fn fresh_and_cached_trees_match_through_random_edits() {
    let mut g = Grid2::default();
    let mut r = Dice(56);
    let mut cache = RouteCache::new(6);
    for _ in 0..1000 {
        let at = c(r.next(8) as Coord, r.next(8) as Coord);
        match r.next(6) {
            0 => {
                g.segments.remove(&at);
                g.version += 1;
                cache.invalidate(&[at]);
            }
            1 | 2 => {
                g.install(at, 1 + r.next(1000), 1 + r.next(8));
                cache.invalidate(&[at]);
            }
            _ => {}
        }
        let from = c(r.next(2) as Coord, 0);
        let packet = 1 + r.next(2);
        let fresh = search(&g, from, packet);
        let hit = cache.tree(&g, from, packet);
        assert_eq!(
            hit.reached().collect::<Vec<_>>(),
            fresh.reached().collect::<Vec<_>>()
        );
        for v in fresh.reached() {
            assert_eq!(hit.time(v), fresh.time(v));
            assert_eq!(hit.path(v), fresh.path(v));
        }
    }
}

struct Pipes;
impl Graph for Pipes {
    fn neighbors(&self, [x, y, _]: Cell, out: &mut Vec<Cell>) {
        out.extend(
            [c(x - 1, y), c(x + 1, y), c(x, y - 1), c(x, y + 1)]
                .into_iter()
                .filter(|&n| self.service_ms(n).is_some()),
        );
    }
    fn service_ms(&self, [x, y, _]: Cell) -> Option<u32> {
        ((0..200).contains(&x) && (0..200).contains(&y) && (x % 2 == 0 || y % 23 == 0))
            .then_some(if (x + y) % 3 == 0 { 1000 } else { 500 })
    }
}
#[test]
#[ignore = "release timing probe"]
fn large_route_and_cache_hit() {
    let start = Instant::now();
    let t = search(&Pipes, c(0, 0), 4);
    let elapsed = start.elapsed();
    assert_eq!(t.reached().count(), 20900);
    let mut cache = RouteCache::new(4);
    cache.tree(&Pipes, c(0, 0), 4);
    let start = Instant::now();
    for _ in 0..1000 {
        black_box(cache.tree(&Pipes, black_box(c(0, 0)), 4));
    }
    let average = start.elapsed() / 1000;
    assert_eq!(cache.hits(), 1000);
    eprintln!("20,900 cells, search {elapsed:?}, average cache hit {average:?}");
}
