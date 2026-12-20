//! 服务端把本次发布的变化应用到与历史同版本的快照来源。
use crate::sync::{PartEvent, PartPose, PartTracked as Tracked};
use mw_wire::WireActorDelta as D;
use mw_world::ChunkPos;
use std::collections::BTreeMap;

pub(super) fn apply_live(live: &mut BTreeMap<ChunkPos, BTreeMap<u64, Tracked>>, e: &PartEvent) {
    match e.delta {
        D::Spawned {
            id,
            kind_slot,
            pos_mm,
            vel_mm_s,
            yaw_mdeg,
        } => {
            let t = Tracked {
                chunk: e.chunk,
                res: e.res,
                seq: e.seq,
                kind_slot,
                pose: PartPose {
                    pos_mm,
                    vel_mm_s,
                    yaw_mdeg,
                },
            };
            live.entry(e.chunk).or_default().insert(id, t);
        }
        D::Moved {
            id,
            pos_mm,
            vel_mm_s,
            yaw_mdeg,
        } => {
            if let Some(t) = live
                .get_mut(&e.chunk)
                .and_then(|m| m.get_mut(&id))
                .filter(|t| t.res == e.res)
            {
                t.seq = e.seq;
                t.pose = PartPose {
                    pos_mm,
                    vel_mm_s,
                    yaw_mdeg,
                };
            }
        }
        D::Removed { id } => {
            if let Some(m) = live.get_mut(&e.chunk) {
                if m.get(&id).is_some_and(|t| t.res == e.res) {
                    m.remove(&id);
                }
                if m.is_empty() {
                    live.remove(&e.chunk);
                }
            }
        }
    }
}
