//! 服务端与客户端串联测试的公共辅助：不经网络，用 `handle` 直接收发字节。

use super::codec::encode_request;
use super::*;
use crate::sync::partition::Op;
use mw_runtime::NameTable;
use mw_session::PlayerId;
use mw_wire::WireActorDelta as D;
use mw_world::ChunkPos;
use std::sync::Arc;

pub(super) const A: ChunkPos = ChunkPos { x: 0, y: 0, z: 0 };
pub(super) const B: ChunkPos = ChunkPos { x: 1, y: 0, z: 0 };
pub(super) const P1: PlayerId = PlayerId(1);
pub(super) const P2: PlayerId = PlayerId(2);
pub(super) const T1: [u8; 32] = [1; 32];
pub(super) const T2: [u8; 32] = [2; 32];

pub(super) fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|n| n.to_string()).collect()
}
pub(super) fn service_with(cfg: PartitionConfig, kinds: &[&str]) -> Arc<PartitionService> {
    let svc = PartitionService::new(cfg, names(kinds), |t| match t[0] {
        1 => Some((P1, 1)),
        2 => Some((P2, 1)),
        _ => None,
    });
    Arc::new(svc.unwrap())
}
pub(super) fn service(cfg: PartitionConfig) -> Arc<PartitionService> {
    service_with(cfg, &["base:wanderer"])
}
pub(super) fn client_with(kinds: &[&str]) -> PartClient {
    PartClient::new(&NameTable::from_names(names(kinds)).unwrap())
}
pub(super) fn client() -> PartClient {
    client_with(&["base:wanderer"])
}
pub(super) fn spawn(id: u64, x: i32) -> D {
    D::Spawned {
        id,
        kind_slot: 0,
        pos_mm: [x, 0, 0],
        vel_mm_s: [0; 3],
        yaw_mdeg: 0,
    }
}
pub(super) fn moved(id: u64, x: i32) -> D {
    D::Moved {
        id,
        pos_mm: [x, 0, 0],
        vel_mm_s: [0; 3],
        yaw_mdeg: 0,
    }
}
pub(super) fn spawn_op(chunk: ChunkPos, id: u64, x: i32) -> Op {
    Op::Spawn {
        chunk,
        delta: spawn(id, x),
    }
}
pub(super) fn move_op(chunk: ChunkPos, id: u64, x: i32) -> Op {
    Op::Move {
        chunk,
        res: 1,
        delta: moved(id, x),
    }
}
/// 一个区块里 `n` 个生物，编号从 `first` 起。
pub(super) fn crowd(chunk: ChunkPos, first: u64, n: u64) -> Vec<Op> {
    (first..first + n)
        .map(|id| spawn_op(chunk, id, 0))
        .collect()
}

/// 服务端处理一份请求（`now` 为 `None` 时用真实时钟）。
pub(super) fn serve(
    svc: &PartitionService,
    ticket: &[u8; 32],
    req: &PartRequest,
    now: Option<u64>,
) -> Vec<u8> {
    let bytes = encode_request(ticket, req.have_table, &req.items);
    match now {
        Some(t) => svc.handle_at(ticket, &bytes[36..], t),
        None => svc.handle(ticket, &bytes[36..]),
    }
    .unwrap()
}
/// 一轮请求：生成请求、服务端处理、客户端应用；回复总量必须在预算内。
pub(super) fn round(
    svc: &PartitionService,
    c: &mut PartClient,
    ticket: &[u8; 32],
    chunks: &[ChunkPos],
) -> PartReport {
    let req = c.request(chunks);
    let raw = serve(svc, ticket, &req, None);
    assert!(raw.len() <= crate::sync::MAX_REPLY_BYTES, "回复超出预算");
    c.apply(&req, &raw).unwrap()
}
/// 一直请求到没有后续内容为止，返回轮数。
pub(super) fn drain(
    svc: &PartitionService,
    c: &mut PartClient,
    ticket: &[u8; 32],
    chunks: &[ChunkPos],
) -> usize {
    for n in 1..200 {
        let r = round(svc, c, ticket, chunks);
        if r.more.is_empty() && r.deferred.is_empty() {
            return n;
        }
    }
    panic!("没有收敛");
}
