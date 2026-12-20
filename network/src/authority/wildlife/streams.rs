//! 将模拟线程的生物变化发布给分区服务。历史、快照、分页与编码都由该服务维护。
use super::wire::{chunk, LIMIT, PAGE};
use crate::sync::{delta_to_wire, PartOp, PartitionConfig, PartitionService};
use anyhow::Result;
use mw_runtime::{ActorBook, ActorDelta};
use mw_session::PlayerId;
use mw_world::ChunkPos;
use std::collections::BTreeMap;

pub(super) struct Streams {
    service: PartitionService,
    // 跨区时须先结束旧驻留，再以同一次发布的序号创建新驻留。
    residents: BTreeMap<u64, (ChunkPos, u64)>,
}

impl Streams {
    pub(super) fn new(limits: super::WildlifeLimits, names: Vec<String>) -> Result<Self> {
        let cfg = PartitionConfig {
            max_chunks: LIMIT,
            page_entities: PAGE,
            history: limits.history,
            store: limits.snapshots,
        };
        Ok(Self {
            // 仅供已验证票据的实时宿主调用 handle_visible，不开放独立的票据入口。
            service: PartitionService::new(cfg, names, |_| None)?,
            residents: BTreeMap::new(),
        })
    }

    pub(super) fn publish(&mut self, book: &ActorBook, changes: &[ActorDelta]) {
        let mut ops = Vec::with_capacity(changes.len());
        let mut arrivals = Vec::new();
        for change in changes {
            let id = match change {
                ActorDelta::Spawned(a) => a.id,
                ActorDelta::Moved { id, .. } | ActorDelta::Removed { id } => *id,
            };
            let current = book.get(id);
            if let Some(&(old, res)) = self.residents.get(&id) {
                if current.is_some_and(|a| chunk(a.pose.pos_mm) == old) {
                    if matches!(change, ActorDelta::Moved { .. }) {
                        ops.push(PartOp::Move {
                            chunk: old,
                            res,
                            delta: delta_to_wire(change),
                        });
                    }
                    continue;
                }
                self.residents.remove(&id);
                ops.push(PartOp::Remove {
                    chunk: old,
                    res,
                    id,
                });
            }
            if let Some(a) = current {
                let pos = chunk(a.pose.pos_mm);
                arrivals.push((id, pos));
                ops.push(PartOp::Spawn {
                    chunk: pos,
                    delta: delta_to_wire(&ActorDelta::Spawned(*a)),
                });
            }
        }
        if let Some(seq) = self.service.publish(&ops) {
            for (id, pos) in arrivals {
                self.residents.insert(id, (pos, seq));
            }
        }
    }

    pub(super) fn unload(&mut self, pos: ChunkPos) {
        self.service.unload(pos);
    }

    pub(super) fn reply(
        &self,
        player: PlayerId,
        body: &[u8],
        subscription: impl Fn(ChunkPos) -> Option<u64>,
    ) -> Result<Vec<u8>> {
        self.service.handle_visible(player, body, subscription)
    }
}

pub(super) fn runtime_chunk(pos: ChunkPos) -> mw_runtime::ChunkPos {
    mw_runtime::ChunkPos {
        x: pos.x,
        y: pos.y,
        z: pos.z,
    }
}
