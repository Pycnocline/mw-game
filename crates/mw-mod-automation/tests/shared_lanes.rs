//! 共用运输图与旧做法比对：旧做法每次查询都由全部线路重建图、从头寻路。
use mw_mod_automation::{Desk, Lane, Lanes, Route};
use mw_pathfind::{search, Cell, Graph};
use mw_runtime::sites::Site;
use mw_runtime::{coord, Coord};
use std::collections::BTreeMap;

/// 改动前的查询，原样保留作参照。
#[derive(Default)]
struct Map {
    ids: BTreeMap<Cell, Cell>,
    cells: Vec<Cell>,
    links: BTreeMap<Cell, Vec<Cell>>,
    costs: Vec<(u32, u32)>,
}
impl Map {
    fn terminal(&mut self, p: Cell) -> Cell {
        *self.ids.entry(p).or_insert_with(|| {
            let n = self.cells.len() as i32;
            self.cells.push(p);
            [coord(n), 0, 0]
        })
    }
}
impl Graph for Map {
    fn neighbors(&self, c: Cell, out: &mut Vec<Cell>) {
        if let Some(next) = self.links.get(&c) {
            out.extend_from_slice(next);
        }
    }
    fn service_ms(&self, c: Cell) -> Option<u32> {
        Some(if c[1] == 0 {
            1
        } else {
            self.costs[c[0] as usize].0 - 1
        })
    }
    fn packet(&self, c: Cell) -> u32 {
        if c[1] == 0 {
            u32::MAX
        } else {
            self.costs[c[0] as usize].1
        }
    }
}
fn rebuilt(
    from: Cell,
    to: Cell,
    packet: u32,
    lanes: &[Lane],
    room: impl Fn(usize) -> u32,
) -> Route {
    let mut map = Map::default();
    let start = map.terminal(from);
    let end = map.terminal(to);
    for (i, line) in lanes.iter().enumerate() {
        if line.ms < 2 {
            continue;
        }
        let a = map.terminal(line.from);
        let b = map.terminal(line.to);
        let edge = [map.costs.len() as Coord, 1, 0];
        map.costs.push((line.ms, room(i)));
        map.links.entry(a).or_default().push(edge);
        map.links.insert(edge, vec![b]);
    }
    let tree = search(&map, start, packet);
    if let Some(ms) = tree.time(end) {
        let path = tree.path(end).unwrap().into_iter();
        return Route::Ready {
            path: path
                .filter(|c| c[1] == 0)
                .map(|c| map.cells[c[0] as usize])
                .collect(),
            travel_ms: ms - 1,
        };
    }
    map.costs.iter_mut().for_each(|c| c.1 = u32::MAX);
    if search(&map, start, packet).time(end).is_some() {
        Route::Blocked
    } else {
        Route::Unreachable
    }
}

struct Watcher {
    desk: Desk,
    item: u32,
    from: Cell,
    to: Cell,
    packet: u32,
}

#[test]
fn shared_lanes_match_rebuilding_the_graph_for_every_desk() {
    let mut seen = [0; 3];
    for seed in 1..=60u64 {
        let mut rng = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut roll = move |n: u64| {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            (rng >> 20) % n
        };
        let chest = |n: u64| [n as Coord * 7 % 5, n as Coord, 0];
        let mut lanes: Vec<Lane> = Vec::new();
        // rooms[物品][线路]
        let mut rooms = vec![Vec::new(); 2];
        let mut desks: Vec<Watcher> = Vec::new();
        let mut shared = Lanes::default();
        let mut revision = 0;
        for step in 0..120 {
            revision += u64::from(roll(4) > 0);
            let fresh = roll(4) > 0;
            if fresh {
                revision += 1;
                for _ in 0..roll(4) {
                    let at = roll(lanes.len() as u64 + 1) as usize;
                    if roll(3) == 0 && at < lanes.len() {
                        lanes.remove(at);
                        for r in &mut rooms {
                            r.remove(at);
                        }
                    } else if lanes.len() < 24 {
                        let lane = Lane {
                            from: chest(roll(8)),
                            to: chest(roll(8)),
                            ms: roll(5) as u32,
                        };
                        lanes.insert(at, lane);
                        rooms.iter_mut().for_each(|r| r.insert(at, 4));
                    }
                }
                for room in rooms.iter_mut().flatten() {
                    if roll(6) == 0 {
                        *room = roll(9) as u32;
                    }
                }
            }
            if desks.len() < 6 && roll(5) == 0 {
                let (item, from, to) = (roll(2) as u32, roll(9), roll(9));
                let packet = 1 + roll(6) as u32;
                if from != to {
                    let (from, to) = (chest(from), chest(to));
                    let mut desk = Desk::place(&["1", "1"]).unwrap();
                    desk.edit("watch", &["base:coal", "5"]).unwrap();
                    let numbers = [
                        item as Coord,
                        from[0],
                        from[1],
                        from[2],
                        to[0],
                        to[1],
                        to[2],
                    ];
                    let mut args = vec!["base:coal".to_owned()];
                    args.extend(numbers.map(|n| n.to_string()));
                    args.push(packet.to_string());
                    let args: Vec<_> = args.iter().map(String::as_str).collect();
                    desk.edit("bind", &args).unwrap();
                    desks.push(Watcher {
                        desk,
                        item,
                        from,
                        to,
                        packet,
                    });
                }
            } else if roll(20) == 0 {
                desks.pop();
            }
            for w in &mut desks {
                if roll(4) == 0 {
                    continue;
                }
                let before = w.desk.view();
                let stock = (roll(8) > 0).then(|| roll(3) as u32);
                let room = |i: usize| rooms[w.item as usize][i];
                shared.refresh(step * 1000, revision, lanes.iter().copied());
                let changed = w.desk.observe(stock, &mut shared, room);
                let want = match stock {
                    Some(_) => rebuilt(w.from, w.to, w.packet, &lanes, room),
                    None => Route::Unreachable,
                };
                let after = w.desk.view();
                assert_eq!(after.route, want, "seed {seed} step {step}");
                let stock = stock.map(u64::from);
                assert_eq!(after.alerts["base:coal"].stock, stock);
                assert_eq!(changed, before != after, "seed {seed} step {step}");
                match want {
                    Route::Ready { .. } => seen[0] += 1,
                    Route::Blocked => seen[1] += 1,
                    _ => seen[2] += 1,
                }
            }
        }
    }
    assert!(seen.iter().all(|&n| n > 100), "三种结果都要覆盖：{seen:?}");
}
