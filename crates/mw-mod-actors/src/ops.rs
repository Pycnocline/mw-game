//! 操作的实际执行：在台账副本上整数推进，产出事件。

use crate::{ActorEvent, ActorsRead, Op};
use mw_runtime::{ActorBook, ActorPose, ChunkPos, Reject};
use std::collections::BTreeSet;

fn events(ds: Vec<mw_runtime::ActorDelta>) -> Vec<ActorEvent> {
    ds.into_iter().map(ActorEvent::from_delta).collect()
}

pub(crate) fn run_op(
    v: &dyn ActorsRead,
    book: &mut ActorBook,
    clock: &mut u64,
    op: &Op,
) -> Result<Vec<ActorEvent>, Reject> {
    match op {
        Op::Spawn { kind, pos_mm } => {
            let h = v.names().handle(kind).ok_or(Reject::Missing)?;
            let spec = *v.specs().get(&h).ok_or(Reject::Missing)?;
            let pose = ActorPose {
                pos_mm: *pos_mm,
                vel_mm_s: [0; 3],
                yaw_mdeg: 0,
            };
            let id = book.spawn(h, spec, pose, *clock);
            Ok(vec![ActorEvent::Spawned {
                id,
                kind: h.0,
                pos_mm: *pos_mm,
            }])
        }
        Op::SpawnWith {
            kind,
            pos_mm,
            residency,
        } => {
            let h = v.names().handle(kind).ok_or(Reject::Missing)?;
            let mut spec = *v.specs().get(&h).ok_or(Reject::Missing)?;
            spec.residency = *residency;
            let pose = ActorPose {
                pos_mm: *pos_mm,
                vel_mm_s: [0; 3],
                yaw_mdeg: 0,
            };
            let id = book.spawn(h, spec, pose, *clock);
            Ok(vec![ActorEvent::Spawned {
                id,
                kind: h.0,
                pos_mm: *pos_mm,
            }])
        }
        Op::SetPose { id, pose } => {
            let d = book.set_pose(*id, *pose);
            if d.is_none() && book.get(*id).is_none() {
                return Err(Reject::Missing);
            }
            Ok(events(d.into_iter().collect()))
        }
        Op::SetNextTurn { id, next_turn_ms } => {
            if !book.set_next_turn_ms(*id, *next_turn_ms) {
                return Err(Reject::Missing);
            }
            Ok(Vec::new())
        }
        Op::Resume { clock_ms } => {
            *clock = (*clock).max(*clock_ms);
            Ok(Vec::new())
        }
        Op::Despawn { id } => {
            book.remove(*id).ok_or(Reject::Missing)?;
            Ok(vec![ActorEvent::Removed { id: *id }])
        }
        Op::Park { region } => Ok(events(book.unload_chunk(*region))),
        Op::Unpark { region } => Ok(events(book.load_chunk(*region))),
        Op::Advance {
            until_ms,
            loaded_regions,
            sim_regions,
        } => {
            if *until_ms < *clock {
                return Err(Reject::Invalid("推进目标早于当前时刻"));
            }
            let loaded: BTreeSet<ChunkPos> = loaded_regions.iter().copied().collect();
            let sim_set: Option<BTreeSet<ChunkPos>> = sim_regions
                .as_ref()
                .map(|regions| regions.iter().copied().collect());
            let away: BTreeSet<ChunkPos> = book
                .active()
                .map(|r| r.pose.chunk())
                .filter(|c| !loaded.contains(c))
                .collect();
            let mut out = Vec::new();
            for c in away {
                out.extend(events(book.unload_chunk(c)));
            }
            for c in &loaded {
                out.extend(events(book.load_chunk(*c)));
            }
            // 敌怪的速度由战斗击退物理（含碰撞、重力与地面摩擦）独占推进，避免被动游走无碰撞重复积分。
            let held_vels: Vec<(u64, ActorPose)> = book
                .active()
                .filter(|r| {
                    r.pose.vel_mm_s != [0; 3]
                        && v.names()
                            .name(r.kind)
                            .is_some_and(|n| n.starts_with("base:mob_"))
                })
                .map(|r| (r.id, r.pose))
                .collect();
            for &(id, pose) in &held_vels {
                book.set_pose(
                    id,
                    ActorPose {
                        vel_mm_s: [0; 3],
                        ..pose
                    },
                );
            }
            let ds = book.step_passive_in(
                *clock,
                *until_ms - *clock,
                v.seed(),
                v.specs(),
                sim_set.as_ref(),
            );
            for (id, pose) in held_vels {
                if let Some(cur) = book.get(id).copied() {
                    book.set_pose(
                        id,
                        ActorPose {
                            vel_mm_s: pose.vel_mm_s,
                            ..cur.pose
                        },
                    );
                }
            }
            out.extend(events(ds));
            *clock = *until_ms;
            Ok(out)
        }
    }
}
