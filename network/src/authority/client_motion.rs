//! 客户端的机器动静查询（`MWM1`）。

use super::client::LiveClient;
use super::motion_query::{decode_reply, request_bytes, MAX_MOTIONS};
use crate::session::Session;
use crate::{limits::REQUEST_DEADLINE, Mode};
use anyhow::{Context, Result};
use mw_factory_host::Motion;
use std::sync::Arc;
use tokio::io::AsyncReadExt;
use tokio::time::timeout;

/// 只问机器动静的客户端。与 [`LiveClient`] 共用连接，可以放进单独的任务。
pub struct MotionClient {
    session: Arc<Session>,
    ticket: [u8; 32],
}

impl LiveClient {
    /// 问机器动静用的客户端。
    pub fn motions(&self) -> MotionClient {
        MotionClient {
            session: self.session(),
            ticket: self.ticket,
        }
    }
}

impl MotionClient {
    /// 这些主格上的机器此刻的状态，顺序同 `cells`，只答前 [`MAX_MOTIONS`] 台。
    pub async fn fetch(&self, mode: Mode, cells: &[[i32; 3]]) -> Result<Vec<Motion>> {
        let asked = cells.len().min(MAX_MOTIONS);
        let req = request_bytes(&self.ticket, cells);
        let (_, reply) = self.session.request(mode, &req).await?;
        let mut bytes = Vec::new();
        let mut reply = reply.take(MAX_MOTIONS as u64 + 1);
        timeout(REQUEST_DEADLINE, reply.read_to_end(&mut bytes))
            .await
            .context("motion request timed out")??;
        decode_reply(&bytes, asked)
    }
}
