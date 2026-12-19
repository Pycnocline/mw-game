//! 一次发布内的操作归并：同一实体在同一驻留里只留最终结果。

use super::event::{delta_id, Event, Op};
use mw_wire::WireActorDelta;
use mw_world::ChunkPos;
use std::collections::BTreeMap;

/// 归并后的单个条目：键是（区块，驻留号，生物编号）。
struct Entry {
    chunk: ChunkPos,
    res: u64,
    delta: WireActorDelta,
    /// 本批里创建的驻留；之后若被移除，整体抵消。
    born_here: bool,
}

/// 把一批操作归并成每个区块的事件序列。
///
/// 客户端只接受严格更新的发布序号，而同批事件序号相同，所以同一实体在同一驻留内的多次
/// 变化必须合成一条：
/// - 生成后移动：一条带最终位姿的 `Spawned`；
/// - 多次移动：一条带最终位姿的 `Moved`；
/// - 移动后移除：只留 `Removed`；
/// - 本批内生成又移除：整体抵消，没有任何客户端见过它；
/// - 已移除的驻留不再接受移动。
///
/// 跨区迁移是不同区块、不同驻留的两个条目，互不影响。各区块内保持首次出现的顺序。
pub(super) fn coalesce(seq: u64, ops: &[Op]) -> BTreeMap<ChunkPos, Vec<Event>> {
    let mut slots: Vec<Option<Entry>> = Vec::new();
    let mut index: BTreeMap<(ChunkPos, u64, u64), usize> = BTreeMap::new();
    for op in ops {
        match *op {
            Op::Spawn { chunk, delta } => {
                let key = (chunk, seq, delta_id(&delta));
                if let Some(&i) = index.get(&key) {
                    slots[i] = Some(Entry {
                        chunk,
                        res: seq,
                        delta,
                        born_here: true,
                    });
                } else {
                    index.insert(key, slots.len());
                    slots.push(Some(Entry {
                        chunk,
                        res: seq,
                        delta,
                        born_here: true,
                    }));
                }
            }
            Op::Move { chunk, res, delta } => {
                let key = (chunk, res, delta_id(&delta));
                match index.get(&key) {
                    Some(&i) => match &mut slots[i] {
                        Some(e) if matches!(e.delta, WireActorDelta::Spawned { .. }) => {
                            e.delta = with_pose(e.delta, delta);
                        }
                        Some(e) if matches!(e.delta, WireActorDelta::Moved { .. }) => {
                            e.delta = delta;
                        }
                        _ => {} // 已移除，丢弃
                    },
                    None => {
                        index.insert(key, slots.len());
                        slots.push(Some(Entry {
                            chunk,
                            res,
                            delta,
                            born_here: false,
                        }));
                    }
                }
            }
            Op::Remove { chunk, res, id } => {
                let key = (chunk, res, id);
                let removed = WireActorDelta::Removed { id };
                match index.get(&key) {
                    Some(&i) => {
                        let born = slots[i].as_ref().is_some_and(|e| e.born_here);
                        slots[i] = if born {
                            None
                        } else {
                            Some(Entry {
                                chunk,
                                res,
                                delta: removed,
                                born_here: false,
                            })
                        };
                    }
                    None => {
                        index.insert(key, slots.len());
                        slots.push(Some(Entry {
                            chunk,
                            res,
                            delta: removed,
                            born_here: false,
                        }));
                    }
                }
            }
        }
    }
    let mut out: BTreeMap<ChunkPos, Vec<Event>> = BTreeMap::new();
    for e in slots.into_iter().flatten() {
        out.entry(e.chunk).or_default().push(Event {
            chunk: e.chunk,
            seq,
            res: e.res,
            delta: e.delta,
        });
    }
    out
}

/// 保留出生记录里的编号与种类，换成 `moved` 的位姿。
fn with_pose(spawned: WireActorDelta, moved: WireActorDelta) -> WireActorDelta {
    match (spawned, moved) {
        (
            WireActorDelta::Spawned { id, kind_slot, .. },
            WireActorDelta::Moved {
                pos_mm,
                vel_mm_s,
                yaw_mdeg,
                ..
            },
        ) => WireActorDelta::Spawned {
            id,
            kind_slot,
            pos_mm,
            vel_mm_s,
            yaw_mdeg,
        },
        (s, _) => s,
    }
}
