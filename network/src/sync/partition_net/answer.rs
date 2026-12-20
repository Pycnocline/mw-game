//! 服务端对单个区块请求项的回答：鉴权、快照分页、增量帧或新建快照。
//!
//! 每种回复都先算出精确的编码大小，放不下就 `Deferred`，不会写出超出本轮预算的内容。

use super::codec::*;
use super::msg::*;
use super::service::{PartitionService, State};
use crate::sync::partition::{Access, PageResult, SnapshotId, Tracked, Version};
use crate::sync::PartEvent;
use mw_session::PlayerId;
use mw_wire::MAX_FRAME;
use mw_world::ChunkPos;

fn denied(st: &State, player: PlayerId, chunk: ChunkPos) -> ChunkReply {
    ChunkReply {
        chunk,
        status: Status::NoAccess,
        payload: Some(Payload::Revoked {
            through: st.subs.revoked_through(player, chunk),
        }),
    }
}

fn deferred(chunk: ChunkPos) -> ChunkReply {
    ChunkReply {
        chunk,
        status: Status::Deferred,
        payload: None,
    }
}

impl PartitionService {
    /// 一页快照最多放多少实体：受本轮剩余空间和配置的页大小限制。放不下一个就是 0。
    fn page_limit(&self, room: usize) -> usize {
        let fit = room
            .min(MAX_FRAME)
            .saturating_sub(RECORD_MIN + SNAPSHOT_HEAD)
            / ENTITY_BYTES;
        fit.min(self.cfg.page_entities)
    }

    /// 回答一个请求项。`room` 是本轮还能放这一项的字节数（已扣除后续各项的保底开销）。
    pub(super) fn one(
        &self,
        st: &mut State,
        player: PlayerId,
        item: &Item,
        access: Access,
        room: usize,
        now: u64,
    ) -> ChunkReply {
        let chunk = item.chunk;
        let sub = match access {
            Access::Granted(e) => e,
            Access::NoAccess => {
                // 真正没有授权：这个玩家在这个区块名下不该再有暂存快照。
                st.floors.remove(&(player, chunk));
                st.store.drop_player_chunk(player, chunk);
                return denied(st, player, chunk);
            }
            Access::Stale => {
                // 撤权后又重新授权：旧订阅的请求作废，但不能动这次新订阅名下的暂存快照。
                return denied(st, player, chunk);
            }
        };
        // 主机可能在两个请求之间撤权再重授。以服务端首次见到此授权的流头为下界，
        // 即使猜中新的订阅代次和旧版号，也只能取得当前快照，不能回看失权期间的事件。
        let (epoch, rev) = st.history.ensure_stream(chunk);
        let floor = st
            .floors
            .entry((player, chunk))
            .or_insert((sub, epoch, rev));
        if (floor.0, floor.1) != (sub, epoch) {
            *floor = (sub, epoch, rev);
            st.store.drop_player_chunk(player, chunk);
        }
        if item.snapshot != 0 && item.sub_epoch == sub {
            return self.continue_snapshot(st, player, item, sub, room, now);
        }
        if item.sub_epoch == 0 || item.stream_epoch != epoch || item.rev < floor.2 {
            return self.begin(st, player, chunk, sub, room, now);
        }
        match st.history.read(chunk, item.stream_epoch, item.rev) {
            crate::sync::PartRead::Current => {
                let reply = ChunkReply {
                    chunk,
                    status: Status::Complete,
                    payload: Some(Payload::Current {
                        sub_epoch: sub,
                        stream_epoch: item.stream_epoch,
                        rev: item.rev,
                    }),
                };
                if chunk_bytes(&reply) <= room {
                    reply
                } else {
                    deferred(chunk)
                }
            }
            crate::sync::PartRead::NeedSnapshot => self.begin(st, player, chunk, sub, room, now),
            crate::sync::PartRead::Frames(frames) => {
                let mut taken: Vec<(u64, Vec<PartEvent>)> = Vec::new();
                let mut used = RECORD_MIN + FRAMES_HEAD;
                let mut all = true;
                for f in frames {
                    let cost = frame_bytes(&f.events);
                    if cost > MAX_FRAME {
                        // 单帧超过协议上限：不论排在第几个、本轮还剩多少空间都发不出去，
                        // 这条流只能走固定版本快照。前面已取的帧照常发，下一轮再换快照。
                        if taken.is_empty() {
                            return self.begin(st, player, chunk, sub, room, now);
                        }
                        all = false;
                        break;
                    }
                    // 帧数在线上占两个字节，小帧可能先耗尽计数再耗尽字节。
                    if taken.len() == u16::MAX as usize || used + cost > room {
                        all = false;
                        break;
                    }
                    used += cost;
                    taken.push((f.rev, f.events.clone()));
                }
                if taken.is_empty() {
                    return deferred(chunk);
                }
                let status = if all {
                    Status::Complete
                } else {
                    Status::Partial
                };
                ChunkReply {
                    chunk,
                    status,
                    payload: Some(Payload::Frames {
                        sub_epoch: sub,
                        stream_epoch: item.stream_epoch,
                        frames: taken,
                    }),
                }
            }
        }
    }

    fn continue_snapshot(
        &self,
        st: &mut State,
        player: PlayerId,
        item: &Item,
        sub: u64,
        room: usize,
        now: u64,
    ) -> ChunkReply {
        let chunk = item.chunk;
        let max = self.page_limit(room);
        if max == 0 {
            // 保留游标：客户端下一轮带着同一个句柄和偏移再来。
            return deferred(chunk);
        }
        match st.store.page(
            SnapshotId(item.snapshot),
            player,
            chunk,
            sub,
            item.offset as usize,
            max,
            now,
        ) {
            PageResult::Page {
                entities,
                next,
                version,
            } => snapshot_reply(
                st,
                chunk,
                sub,
                version,
                item.snapshot,
                item.offset,
                next,
                entities,
            ),
            PageResult::Restart if room >= RECORD_MIN + RESTART_PAYLOAD => ChunkReply {
                chunk,
                status: Status::Complete,
                payload: Some(Payload::Restart),
            },
            PageResult::Restart => deferred(chunk),
            PageResult::NoAccess => denied(st, player, chunk),
        }
    }

    /// 给区块建一份固定版本快照并返回第一页。能一页放下就直接返回，不占暂存额度；
    /// 要分页才暂存，并且先预检额度，被拒绝时不复制实体、不持锁做无用功。
    fn begin(
        &self,
        st: &mut State,
        player: PlayerId,
        chunk: ChunkPos,
        sub: u64,
        room: usize,
        now: u64,
    ) -> ChunkReply {
        let max = self.page_limit(room);
        let count = st.live.get(&chunk).map_or(0, |m| m.len());
        // 空块也要有一页的位置。
        if room < RECORD_MIN + SNAPSHOT_HEAD || (count > 0 && max == 0) {
            return deferred(chunk);
        }
        let (stream_epoch, rev) = st.history.ensure_stream(chunk);
        let version = Version { stream_epoch, rev };
        if let Some(id) = st.store.reusable(player, chunk, sub, version, now) {
            let first = Item {
                snapshot: id.0,
                ..Item::new(chunk)
            };
            return self.continue_snapshot(st, player, &first, sub, room, now);
        }
        let all = |st: &State| -> Vec<(u64, Tracked)> {
            st.live
                .get(&chunk)
                .map(|m| m.iter().map(|(k, v)| (*k, *v)).collect())
                .unwrap_or_default()
        };
        if count <= max {
            // 单页：不暂存。
            return snapshot_reply(st, chunk, sub, version, 0, 0, None, all(st));
        }
        if !st.store.admits(player, chunk, count) {
            return deferred(chunk);
        }
        let Ok(id) = st.store.begin(player, chunk, sub, version, all(st), now) else {
            return deferred(chunk);
        };
        match st.store.page(id, player, chunk, sub, 0, max, now) {
            PageResult::Page {
                entities,
                next,
                version,
            } => snapshot_reply(st, chunk, sub, version, id.0, 0, next, entities),
            _ => deferred(chunk),
        }
    }
}

/// 组装一页快照回复。末页如果区块修订号已经走过快照版本，状态给 `Partial`，
/// 让客户端装完立刻续取增量，不会停在旧状态上还报告已追平。
#[allow(clippy::too_many_arguments)]
fn snapshot_reply(
    st: &State,
    chunk: ChunkPos,
    sub: u64,
    version: Version,
    snapshot: u64,
    offset: u32,
    next: Option<usize>,
    entities: Vec<SnapEntity>,
) -> ChunkReply {
    let behind = st.history.head(chunk) != Some((version.stream_epoch, version.rev));
    ChunkReply {
        chunk,
        status: if next.is_some() || behind {
            Status::Partial
        } else {
            Status::Complete
        },
        payload: Some(Payload::Snapshot {
            sub_epoch: sub,
            stream_epoch: version.stream_epoch,
            rev: version.rev,
            snapshot,
            offset,
            next: next.map_or(NO_NEXT, |n| n as u32),
            entities,
        }),
    }
}
