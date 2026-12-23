//! 分步预算、增量重检与大空间规模。

mod common;

use common::*;
use mw_enclosure::{Limits, RoomId, Rooms, Verdict};
use mw_world::{from_i64, BlockId, BlockPos, Coord, AIR};

fn drive(rooms: &mut Rooms, g: &Grid, budget: u64) -> Vec<RoomId> {
    let mut done = Vec::new();
    for _ in 0..10_000 {
        done.extend(rooms.step(g, classify, budget));
    }
    done
}

fn change(rooms: &mut Rooms, g: &mut Grid, pos: BlockPos, new: BlockId) {
    let old = g.set.get(&pos).copied().unwrap_or(AIR);
    g.put(pos, new);
    rooms.block_changed(pos, old, new, classify);
}

#[test]
fn budget_slicing_gives_the_same_result() {
    let mut g = Grid::default();
    g.boxed(p(0, 0, 0), 9, 5, 7);
    let mut rooms = Rooms::new(Limits::default());
    let id = rooms.add(p(0, 0, 0));
    assert!(rooms.step(&g, classify, 10).is_empty());
    assert!(rooms.get(id).unwrap().checking());
    assert_eq!(drive(&mut rooms, &g, 7), vec![id]);
    let got = rooms.get(id).unwrap().verdict().unwrap();
    assert_eq!(got, &Verdict::Formed(g.formed(p(0, 0, 0))));
}

#[test]
fn only_the_touched_room_is_rechecked() {
    let mut g = Grid::default();
    g.boxed(p(0, 0, 0), 4, 3, 4);
    g.boxed(p(20, 0, 0), 4, 3, 4);
    let mut rooms = Rooms::new(Limits::default());
    let (a, b) = (rooms.add(p(0, 0, 0)), rooms.add(p(20, 0, 0)));
    assert_eq!(rooms.step(&g, classify, u64::MAX), vec![a, b]);

    change(&mut rooms, &mut g, p(1, 0, 1), MACHINE);
    assert!(!rooms.get(a).unwrap().checking());

    change(&mut rooms, &mut g, p(4, 1, 1), AIR);
    assert!(rooms.get(a).unwrap().checking());
    assert!(!rooms.get(b).unwrap().checking());
    // 检查中仍保留上一次结论。
    assert!(matches!(
        rooms.get(a).unwrap().verdict(),
        Some(Verdict::Formed(_))
    ));
    assert_eq!(rooms.step(&g, classify, u64::MAX), vec![a]);
    assert!(matches!(
        rooms.get(a).unwrap().verdict(),
        Some(Verdict::Leaking(_))
    ));

    change(&mut rooms, &mut g, p(4, 1, 1), DOOR_CLOSED);
    assert_eq!(rooms.step(&g, classify, u64::MAX), vec![a]);
    assert!(matches!(
        rooms.get(a).unwrap().verdict(),
        Some(Verdict::Formed(_))
    ));
    change(&mut rooms, &mut g, p(4, 1, 1), DOOR_OPEN);
    assert!(!rooms.get(a).unwrap().checking());
}

/// 三万列、层高 8。耗时随机器而异，只打印不设墙钟断言。
#[test]
fn thirty_thousand_columns() {
    let mut g = Grid::default();
    g.boxed(p(0, 0, 0), 200, 8, 150);
    let started = std::time::Instant::now();
    let f = g.formed(p(0, 0, 0));
    println!("30k columns: {:?}", started.elapsed());
    assert_eq!(
        (f.interior.columns(), f.interior.cells()),
        (30_000, 240_000)
    );
}

/// 地板破了一格：缺口报在旁边那一列上，补的是地板那一格，也要重检。
#[test]
fn mending_a_floor_hole_is_noticed() {
    let mut g = Grid::default();
    g.boxed(p(0, 0, 0), 5, 4, 5);
    let mut rooms = Rooms::new(Limits::default());
    let id = rooms.add(p(0, 0, 0));
    rooms.step(&g, classify, u64::MAX);
    for (block, formed) in [(AIR, false), (WALL, true)] {
        change(&mut rooms, &mut g, p(3, -1, 3), block);
        rooms.step(&g, classify, u64::MAX);
        let verdict = rooms.get(id).unwrap().verdict();
        assert_eq!(matches!(verdict, Some(Verdict::Formed(_))), formed);
    }
}

/// 离原点很远的房间，成形结果和原点处只差平移（Issue #2474）。
#[test]
fn a_far_room_is_the_same_as_at_the_origin() {
    let form = |off: Coord| {
        let o = BlockPos::new(off, 0, off);
        let mut g = Grid::default();
        g.boxed(o, 9, 5, 7);
        g.put(o.offset([-1, 0, 3]), DOOR_CLOSED);
        let f = g.formed(o);
        let runs: Vec<_> = f.interior.runs().collect();
        let runs: Vec<_> = runs
            .iter()
            .map(|r| (r.x - off, r.z - off, r.lo, r.hi))
            .collect();
        assert_eq!(
            mw_enclosure::digest(&g, &f.interior, classify),
            Some(f.digest)
        );
        (runs, f.interior.cells(), f.doors.len())
    };
    let near = form(0);
    assert_eq!((near.1, near.2), (9 * 5 * 7, 1));
    for off in [
        2_000_000_000,
        (1 << 31) + 4096,
        99_900_000_000,
        -99_900_000_000,
    ] {
        let Some(off) = from_i64(off) else { continue };
        assert_eq!(form(off), near, "{off}");
    }
}
