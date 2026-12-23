//! 没有目标的敌怪要自己走动：创造模式里只有这一条路径。
use mw_runtime::{coord, Coord};

use super::tests::{open_empty, Flat};
use super::*;
use mw_runtime::ActorPose;
use std::collections::BTreeMap;

/// 三只敌怪在没有任何目标时走一分钟游戏时间，返回每只走过的不同格子数和终点。
fn minute() -> (Vec<usize>, Vec<ActorPose>) {
    let mut host = open_empty(11);
    let g = Flat { light: 0 };
    let mut mobs: Vec<(u64, ActorPose)> = (1..=3)
        .map(|id| {
            let pose = ActorPose {
                pos_mm: [coord(id as i32 * 4_000), 5_000, 0],
                vel_mm_s: [0; 3],
                yaw_mdeg: 0,
            };
            (id, pose)
        })
        .collect();
    let mut seen: BTreeMap<u64, std::collections::BTreeSet<[Coord; 2]>> = BTreeMap::new();
    for step in 1..=1_200u64 {
        let out = host.step_ai(step * MOB_STEP_MS, MOB_STEP_MS, &mobs, &[], &g);
        assert!(out.hits.is_empty() && out.frozen.is_empty());
        assert_eq!(out.idle, vec![1, 2, 3]);
        for (id, pose) in out.strolls {
            mobs.iter_mut().find(|m| m.0 == id).unwrap().1 = pose;
        }
        for &(id, p) in &mobs {
            let cell = [p.pos_mm[0].div_euclid(1_000), p.pos_mm[2].div_euclid(1_000)];
            seen.entry(id).or_default().insert(cell);
        }
    }
    (
        seen.values().map(|s| s.len()).collect(),
        mobs.iter().map(|m| m.1).collect(),
    )
}

#[test]
fn mobs_with_nobody_to_chase_wander_and_replay_the_same() {
    let (cells, end) = minute();
    assert!(cells.iter().all(|&n| n > 5), "每只都走动过：{cells:?}");
    assert_eq!(minute().1, end);
}
