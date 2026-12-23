//! 客户端的载具查询（`MWU1`）和驾驶按键（`MWD1`）。

use super::client::LiveClient;
use super::vehicle_query::helm::{decode_tell, encode_helm, HELM_REQUEST, MAX_TELL};
use super::vehicle_query::{decode_frame, encode_ask, MAX_FRAME, VEHICLE_REQUEST};
use crate::session::Session;
use crate::{limits::REQUEST_DEADLINE, Mode, Transport};
use anyhow::{Context, Result};
use mw_fleet::{HelmAsk, HelmTell, VehicleAsk, VehicleFrame};
use std::sync::Arc;
use tokio::io::AsyncReadExt;
use tokio::time::timeout;

/// 只问载具的客户端。与 [`LiveClient`] 共用连接，可以放进单独的任务。
pub struct VehicleClient {
    session: Arc<Session>,
    ticket: [u8; 32],
}

impl LiveClient {
    /// 问载具用的客户端。
    pub fn vehicles(&self) -> VehicleClient {
        VehicleClient {
            session: self.session(),
            ticket: self.ticket,
        }
    }
}

impl VehicleClient {
    /// 报上司机的按键，取回那辆载具走完哪一步时在哪；没在开那辆时没有。
    /// 可以同时有好几份在途，用哪种协议也说出来：TCP 上一次只走一份。
    pub async fn steer(&self, mode: Mode, ask: &HelmAsk) -> Result<(Transport, Option<HelmTell>)> {
        let mut req = HELM_REQUEST.to_vec();
        req.extend_from_slice(&self.ticket);
        req.extend(encode_helm(ask));
        let (transport, reply) = self.session.request(mode, &req).await?;
        let mut bytes = Vec::new();
        timeout(
            REQUEST_DEADLINE,
            reply.take(MAX_TELL as u64 + 1).read_to_end(&mut bytes),
        )
        .await
        .context("helm request timed out")??;
        Ok((transport, decode_tell(&bytes)?))
    }

    /// 报上手里已有的，取回周围载具此刻的样子。
    pub async fn fetch(&self, mode: Mode, ask: &VehicleAsk) -> Result<VehicleFrame> {
        let mut req = VEHICLE_REQUEST.to_vec();
        req.extend_from_slice(&self.ticket);
        req.extend(encode_ask(ask));
        let (_, reply) = self.session.request(mode, &req).await?;
        let mut bytes = Vec::new();
        timeout(
            REQUEST_DEADLINE,
            reply.take(MAX_FRAME as u64 + 1).read_to_end(&mut bytes),
        )
        .await
        .context("vehicle request timed out")??;
        decode_frame(&bytes)
    }
}
