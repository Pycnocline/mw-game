//! 服务端场景里的掉落和生物换成游戏层的记录。

use mw_net::SceneDrop;
use mw_network::authority::WildActor;
use mw_play::{RemoteActor, RemoteDrop};

/// 一份掉落。
pub fn scene_drop(d: SceneDrop) -> RemoteDrop {
    RemoteDrop {
        id: d.id,
        item: d.item,
        pos_mm: d.pos_mm,
        local_pos_mm: d.local_pos_mm,
        dim: d.dim,
        space_id: d.space_id,
        frame: d.frame,
        time_ms: d.time_ms,
        version: d.version,
        count: d.count,
    }
}

/// 一只生物。
pub fn remote_actor(a: WildActor) -> RemoteActor {
    RemoteActor {
        id: a.id,
        kind: a.kind,
        pos_mm: a.pos_mm,
        vel_mm_s: a.vel_mm_s,
        yaw_mdeg: a.yaw_mdeg,
        hurt_seq: a.hurt_seq,
    }
}
