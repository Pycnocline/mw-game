//! 远处的工程队和原点附近的走同样的路、花同样的时间。

use mw_command::Area;
use mw_coord::{coord, Coord, HORIZONTAL_LIMIT};
use mw_crew::{plan, Crew, Job, Outcome, Site, Task};

/// 高度 9 以下是实心的平地。
struct Flat(Vec<Task>);

impl Site for Flat {
    fn work(&mut self, task: Task) -> Outcome {
        self.0.push(task);
        Outcome::Done
    }

    fn standable(&self, cell: [Coord; 3]) -> bool {
        cell[1] == 10
    }
}

/// 在 `at` 处挖一小片，返回每步各单位相对 `at` 的毫米位置，以及挖掉的相对格子。
fn dig(at: Coord) -> (Vec<[i64; 3]>, Vec<[Coord; 3]>) {
    let area = Area {
        min: [at, at],
        max: [at + 5, at + 3],
    };
    let mut crew = Crew::default();
    let tasks = plan(area, Job::Dig(1), |_, _| Some(9));
    crew.order([at - 6, 10, at], tasks);
    let mut site = Flat(Vec::new());
    let mut path = Vec::new();
    for _ in 0..400 {
        for (p, _) in crew.drones().chain(crew.trucks()) {
            let near = [p.x - at as f64, p.y, p.z - at as f64];
            path.push(near.map(|v| (v * 100.).round() as i64));
        }
        if crew.advance(50, &mut site) {
            break;
        }
    }
    let done = site
        .0
        .iter()
        .map(|t| [t.pos[0] - at, t.pos[1], t.pos[2] - at]);
    (path, done.collect())
}

#[test]
fn far_crews_match_the_ones_at_the_origin() {
    let near = dig(0);
    assert_eq!(near.1.len(), 24);
    let edge = Coord::try_from(HORIZONTAL_LIMIT).unwrap() - coord(4096);
    for at in [1_000_000, -1_000_000, edge, -edge] {
        let far = dig(at);
        assert_eq!(far.1, near.1, "{at}");
        assert_eq!(far.0.len(), near.0.len(), "{at}");
        // 位置按相对工程仓的偏移推进，只剩换成世界位置那一次舍入。
        for (a, b) in far.0.iter().zip(&near.0) {
            assert!(
                a.iter().zip(b).all(|(a, b)| (a - b).abs() <= 1),
                "{at} {a:?} {b:?}"
            );
        }
    }
}
