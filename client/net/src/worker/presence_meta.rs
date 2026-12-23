//! 客户端位姿上报的参考系戳记跟踪与带 [`MoveMeta`] 通道分发。

use crate::trail::Unconfirmed;
use mw_network::authority::{FrameStamp, LiveClient, MotionState, MoveMeta, PlayerMove, Presence};
use mw_network::{Mode, RequestError, Transport};
use std::sync::{Arc, Mutex};

/// 跟踪服务端权威回执的 `(dim, space, time_ms, version)` 戳记，保证不回退。
#[derive(Clone)]
pub(super) struct StampTracker(Arc<Mutex<FrameStamp>>);

impl Default for StampTracker {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(FrameStamp::new(
            "base:overworld",
            None,
            0,
            0,
        ))))
    }
}

impl StampTracker {
    /// 读取当前已知的最新戳记。
    pub(super) fn snapshot(&self) -> FrameStamp {
        self.0
            .lock()
            .map(|s| s.clone())
            .unwrap_or_else(|_| FrameStamp::new("base:overworld", None, 0, 0))
    }

    /// 用服务端回执的权威戳记单调更新；跨维度或切换空间时整体替换。
    pub(super) fn observe(&self, reply: Option<&MoveMeta>) {
        let Some(meta) = reply else {
            return;
        };
        let Ok(mut cur) = self.0.lock() else {
            return;
        };
        let next = &meta.stamp;
        if cur.dim != next.dim || cur.space != next.space {
            *cur = next.clone();
            return;
        }
        cur.time_ms = cur.time_ms.max(next.time_ms);
        cur.version = cur.version.max(next.version);
    }

    /// 构造默认静止的 [`MoveMeta`]（用于入场租约申请与主动离开）。
    pub(super) fn idle_meta(&self) -> MoveMeta {
        MoveMeta {
            stamp: self.snapshot(),
            motion: MotionState::default(),
        }
    }
}

/// 经扩展通道发送轨迹：单步且无未决挖放时优先走 `update_presence_ext`，否则走 `report_path_ext`。
pub(super) async fn send_trail(
    client: &LiveClient,
    mode: Mode,
    lease_id: u64,
    trail: &Unconfirmed,
    stamps: &StampTracker,
    allow_point: bool,
) -> anyhow::Result<(Transport, Presence, Option<MoveMeta>)> {
    let meta = trail.move_meta(&stamps.snapshot());
    if allow_point {
        if let Some(mv) = trail.single_move(lease_id) {
            match client.update_presence_ext(mode, mv, &meta).await {
                Ok(ok) => return Ok(ok),
                // 服务端传送或并发推进可能使单点戳记暂时落后；回退路径扩展通道刷新戳记，不断线。
                // 远端只回“请求被拒”，不带原因，本机直连才带原文。别的拒绝原因在路径通道照样报错。
                Err(e) if stale(&e) => {}
                Err(e) => return Err(e),
            }
        }
    }
    client
        .report_path_ext(mode, &trail.path(lease_id), &meta)
        .await
}

fn stale(e: &anyhow::Error) -> bool {
    matches!(RequestError::of(e), Some(RequestError::Rejected))
        || e.to_string().contains("stale motion")
}

/// 用于入场或离场的单点扩展上报包装。
pub(super) async fn send_point(
    client: &LiveClient,
    mode: Mode,
    mv: PlayerMove,
    stamps: &StampTracker,
) -> anyhow::Result<(Transport, Presence)> {
    let meta = stamps.idle_meta();
    let (transport, presence, out_meta) = client.update_presence_ext(mode, mv, &meta).await?;
    stamps.observe(out_meta.as_ref());
    Ok((transport, presence))
}
