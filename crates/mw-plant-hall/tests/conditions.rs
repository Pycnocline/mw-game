//! 能力点汇总、定级缺项与嵌套层数。

use mw_enclosure::{Interior, Run};
use mw_plant_hall::{
    census, depths, evaluate, inner_minimum, Capability, HallType, Missing, Need, Per, Size,
};
use mw_world::BlockPos;

/// `x0..x0+w` × `z0..z0+d`、高 `h`，挖去给定矩形（连同它的墙）。
fn room(x0: i32, z0: i32, w: i32, d: i32, h: i32, hole: Option<(i32, i32, i32)>) -> Interior {
    let inside = |x: i32, z: i32| {
        hole.is_some_and(|(a, b, n)| (a..a + n).contains(&x) && (b..b + n).contains(&z))
    };
    Interior::from_runs((x0..x0 + w).flat_map(|x| {
        (z0..z0 + d)
            .filter(move |&z| !inside(x, z))
            .map(move |z| Run {
                x,
                z,
                lo: 0,
                hi: h - 1,
            })
    }))
}

fn fab() -> HallType {
    HallType {
        name: "wafer".into(),
        min_cleanliness: 99,
        needs: vec![
            Need {
                capability: Capability::Antistatic,
                amount: 1,
                per: Per::Columns(1),
            },
            Need {
                capability: Capability::Exhaust,
                amount: 2,
                per: Per::Cells(100),
            },
        ],
        produces: true,
    }
}

#[test]
fn census_counts_each_block_once() {
    let interior = room(0, 0, 3, 3, 2, None);
    // 一块地板、一块墙角旁的墙、一个内部设备、一块不相邻的方块。
    let points = census(&interior, |p| {
        [
            (BlockPos::new(0, -1, 0), Capability::Antistatic),
            (BlockPos::new(-1, 0, 0), Capability::Filter(2)),
            (BlockPos::new(1, 0, 1), Capability::Exhaust),
            (BlockPos::new(9, 0, 9), Capability::Exhaust),
        ]
        .iter()
        .find(|(at, _)| *at == p)
        .map(|&(_, c)| (c, 5))
    });
    assert_eq!(points.get(Capability::Antistatic), 5);
    assert_eq!(points.airflow(1), 5);
    assert_eq!(points.airflow(3), 0);
    assert_eq!(points.get(Capability::Exhaust), 5);
}

#[test]
fn missing_items_are_listed_and_cleared() {
    let interior = room(0, 0, 10, 10, 4, None);
    let mut points = mw_plant_hall::Points::default();
    points.add(Capability::Filter(1), 400);
    points.add(Capability::Filter(2), 100);
    let got = evaluate(&fab(), &interior, &points, 1);
    assert_eq!((got.size, got.ceiling, got.airflow), (Size::Small, 95, 500));
    assert_eq!(
        got.missing,
        [
            Missing::Grade {
                ceiling: 95,
                need: 99
            },
            Missing::Points {
                capability: Capability::Antistatic,
                have: 0,
                need: 100
            },
            Missing::Points {
                capability: Capability::Exhaust,
                have: 0,
                need: 8
            },
        ]
    );
    points.add(Capability::Filter(2), 300);
    points.add(Capability::Antistatic, 100);
    points.add(Capability::Exhaust, 8);
    let got = evaluate(&fab(), &interior, &points, 1);
    assert_eq!((got.ceiling, got.missing), (99, vec![]));
    assert_eq!(
        evaluate(&fab(), &interior, &points, 4).missing,
        [Missing::TooDeep(4)]
    );
}

#[test]
fn nesting_depth_and_inner_minimum() {
    let outer = room(0, 0, 20, 20, 8, Some((4, 4, 11)));
    let middle = room(5, 5, 9, 9, 6, Some((7, 7, 5)));
    let inner = room(8, 8, 3, 3, 3, None);
    let neighbour = room(30, 0, 4, 4, 4, None);
    assert_eq!(depths(&[&outer, &middle, &inner, &neighbour]), [1, 2, 3, 1]);
    assert_eq!(inner_minimum(90, &[]), 90);
    assert_eq!(inner_minimum(90, &[90, 95]), 96);
    assert_eq!(inner_minimum(99, &[100]), 100);
}
