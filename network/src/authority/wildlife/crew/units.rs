//! 把飞行机和工程车当成短命的生物个体广播出去，客户端按种类名画。它们不进存档。

use crate::authority::wildlife::{run_actors, wire, ActorOp, ActorsRead, Wildlife};
use mw_crew::{working_mark, Crew, DRONE_KIND, TRUCK_KIND};
use mw_mod_actors::ActorsState;
use mw_runtime::{ActorDelta, ActorPose, ActorSpec, Residency};

/// 飞行机的外形。位置由工程队给出，自己不走动。
pub(in crate::authority::wildlife) const DRONE_SPEC: ActorSpec = ActorSpec {
    half_width_mm: 350,
    height_mm: 400,
    speed_mm_s: 0,
    residency: Residency::Ephemeral,
};
/// 地面工程车的外形。
pub(in crate::authority::wildlife) const TRUCK_SPEC: ActorSpec = ActorSpec {
    half_width_mm: 450,
    height_mm: 900,
    ..DRONE_SPEC
};

/// 隔几个步长广播一次位置。
const SHOW_EVERY: u32 = 2;

/// 一队单位对应的个体编号，按飞行机、工程车的顺序。
#[derive(Default)]
pub(super) struct Units {
    ids: Vec<Option<(&'static str, u64)>>,
    beat: u32,
}

/// 这个种类名是不是工程单位。
fn is_unit(kind: &str) -> bool {
    kind == DRONE_KIND || kind == TRUCK_KIND
}

impl Wildlife {
    /// 按工程队此刻的位置摆放个体。所在区块没加载的先撤下，加载后再放回。
    pub(super) fn show_units(&mut self, units: &mut Units, crew: &Crew) {
        units.beat += 1;
        if units.beat % SHOW_EVERY != 1 {
            return;
        }
        let drones = crew.drones().map(|u| (DRONE_KIND, u));
        let all: Vec<_> = drones
            .chain(crew.trucks().map(|u| (TRUCK_KIND, u)))
            .collect();
        for gone in units.ids.drain(all.len().min(units.ids.len())..) {
            self.recall(gone);
        }
        units.ids.resize(all.len(), None);
        for (slot, (kind, (pos, working))) in units.ids.iter_mut().zip(all) {
            let pose = ActorPose {
                pos_mm: pos.to_array().map(|v| (v * 1000.0).round() as i32),
                vel_mm_s: [0; 3],
                yaw_mdeg: working_mark(working),
            };
            if !self.loaded.contains(&wire::chunk(pose.pos_mm)) {
                self.recall(slot.take());
                continue;
            }
            // 区块卸载时个体已经随之消失，要重新放。
            let live = slot.filter(|(k, id)| *k == kind && self.actors.book().get(*id).is_some());
            if live.is_none() {
                self.recall(slot.take());
            }
            let Some((_, id)) = live.or_else(|| self.spawn_unit(kind, pose.pos_mm)) else {
                continue;
            };
            *slot = Some((kind, id));
            if self.actors.book().get(id).is_some_and(|r| r.pose != pose) {
                self.run_actor_op(ActorOp::SetPose { id, pose });
            }
        }
    }

    /// 撤下一队的全部个体。
    pub(super) fn recall_units(&mut self, units: &mut Units) {
        for unit in units.ids.drain(..) {
            self.recall(unit);
        }
    }

    fn recall(&mut self, unit: Option<(&'static str, u64)>) {
        if let Some((_, id)) = unit {
            self.run_actor_op(ActorOp::Despawn { id });
        }
    }

    fn spawn_unit(&mut self, kind: &'static str, pos_mm: [i32; 3]) -> Option<(&'static str, u64)> {
        let op = ActorOp::SpawnWith {
            kind: kind.to_owned(),
            pos_mm,
            residency: Residency::Ephemeral,
        };
        let id = self.run_actor_op(op).into_iter().find_map(|d| match d {
            ActorDelta::Spawned(rec) => Some(rec.id),
            _ => None,
        })?;
        self.run_actor_op(ActorOp::SetNextTurn {
            id,
            next_turn_ms: u64::MAX,
        });
        Some((kind, id))
    }

    /// 存档用的生物状态：去掉工程单位，读档后不会留下没人管的空壳。
    pub(in crate::authority::wildlife) fn actors_to_save(
        &self,
    ) -> std::borrow::Cow<'_, ActorsState> {
        let names = self.actors.names();
        let book = self.actors.book();
        let units: Vec<u64> = book
            .active()
            .chain(book.parked())
            .filter(|r| names.name(r.kind).is_some_and(is_unit))
            .map(|r| r.id)
            .collect();
        if units.is_empty() {
            return std::borrow::Cow::Borrowed(&self.actors);
        }
        let mut kept = self.actors.clone();
        for id in units {
            // 编号刚从台账里取出，删不掉只会是台账坏了；留着它也不影响存档。
            let _ = run_actors(&mut kept, ActorOp::Despawn { id });
        }
        std::borrow::Cow::Owned(kept)
    }
}
