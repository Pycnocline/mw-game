//! 宿主操作：覆盖留存策略的生成、设位姿、设转向时刻与跳过停放时间。

use super::*;
use mw_runtime::{coord, Coord};
use mw_runtime::{ActorPose, Reject};

fn spawn_id(s: &mut ActorsState, pos: [Coord; 3]) -> u64 {
    spawn(s, "base:cow", pos);
    s.book.active().map(|r| r.id).max().unwrap()
}

fn pose(x: i32) -> ActorPose {
    ActorPose {
        pos_mm: [coord(x), 0, 0],
        vel_mm_s: [0; 3],
        yaw_mdeg: 90_000,
    }
}

#[test]
fn spawn_with_overrides_residency_only_for_that_individual() {
    let mut s = state();
    run(
        &mut s,
        Op::SpawnWith {
            kind: "base:cow".into(),
            pos_mm: [0; 3],
            residency: Residency::Ephemeral,
        },
    )
    .unwrap();
    spawn(&mut s, "base:cow", [1_000, 0, 0]);
    let kinds: Vec<_> = s.book.active().map(|r| r.residency).collect();
    assert_eq!(kinds, [Residency::Ephemeral, Residency::Persistent]);
    let bad = Op::SpawnWith {
        kind: "base:nope".into(),
        pos_mm: [0; 3],
        residency: Residency::Persistent,
    };
    assert_eq!(run(&mut s, bad), Err(Reject::Missing));
}

#[test]
fn set_pose_and_next_turn_need_an_active_entity() {
    let mut s = state();
    let id = spawn_id(&mut s, [0; 3]);
    run(
        &mut s,
        Op::SetPose {
            id,
            pose: pose(500),
        },
    )
    .unwrap();
    assert_eq!(s.book.get(id).unwrap().pose, pose(500));
    run(
        &mut s,
        Op::SetNextTurn {
            id,
            next_turn_ms: u64::MAX,
        },
    )
    .unwrap();
    assert_eq!(s.book.get(id).unwrap().next_turn_ms, u64::MAX);
    let ghost = id + 99;
    assert_eq!(
        run(
            &mut s,
            Op::SetPose {
                id: ghost,
                pose: pose(1)
            }
        ),
        Err(Reject::Missing)
    );
    assert_eq!(
        run(
            &mut s,
            Op::SetNextTurn {
                id: ghost,
                next_turn_ms: 1
            }
        ),
        Err(Reject::Missing)
    );
}

#[test]
fn resume_lifts_the_clock_without_stepping() {
    let mut s = state();
    let id = spawn_id(&mut s, [0; 3]);
    let before = *s.book.get(id).unwrap();
    run(&mut s, Op::Resume { clock_ms: 50_000 }).unwrap();
    assert_eq!(s.clock_ms, 50_000);
    assert_eq!(*s.book.get(id).unwrap(), before, "不推进");
    run(&mut s, Op::Resume { clock_ms: 10 }).unwrap();
    assert_eq!(s.clock_ms, 50_000, "不倒退");
}

#[test]
fn advance_skips_passive_velocity_integration_for_combat_mobs() {
    let mut s = ActorsState::new(1, &[("base:mob_wanderer", spec(Residency::Ephemeral))]).unwrap();
    spawn(&mut s, "base:mob_wanderer", [0, 5_000, 0]);
    let id = s.book.active().next().unwrap().id;
    let kb_pose = ActorPose {
        pos_mm: [0, 5_000, 0],
        vel_mm_s: [6_000, 3_500, 0],
        yaw_mdeg: 0,
    };
    run(&mut s, Op::SetPose { id, pose: kb_pose }).unwrap();
    run(
        &mut s,
        Op::SetNextTurn {
            id,
            next_turn_ms: u64::MAX,
        },
    )
    .unwrap();
    run(
        &mut s,
        Op::Advance {
            until_ms: 1_000,
            loaded_regions: vec![mw_runtime::ChunkPos { x: 0, y: 0, z: 0 }],
            sim_regions: None,
        },
    )
    .unwrap();
    assert_eq!(s.book.get(id).unwrap().pose, kb_pose);
}
