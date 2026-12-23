//! 载具的位置查询（`MWU1`）：客户端每秒约二十次报上驾驶按键，取回周围载具此刻的姿态。
//!
//! 方块只在客户端手里的那份过时时才带上，平时一辆不到一百字节。编解码在 [`wire`]。

mod wire;

pub use wire::VEHICLE_RANGE;
pub(crate) use wire::{decode_frame, encode_ask, MAX_ASK, MAX_FRAME};

use super::service::AuthorityService;
use super::state::{AuthorityState, SimRequest};
use anyhow::{ensure, Context, Result};
use mw_fleet::{VehicleAsk, VehicleFrame, VehicleView};
use mw_world::BlockPos;
use std::collections::BTreeMap;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::oneshot;

pub(crate) const VEHICLE_REQUEST: &[u8; 4] = b"MWU1";

/// 排进模拟线程的一次查询。
pub(super) struct Query {
    ticket: [u8; 32],
    ask: VehicleAsk,
    reply: oneshot::Sender<Result<VehicleFrame>>,
}

impl Query {
    /// 按玩家当前所在维度读。
    pub(super) fn respond(self, st: &mut AuthorityState) {
        let dim = super::dim_route::issuer_dim(st, &self.ticket);
        let res = st
            .in_dim(&dim, |st| answer(st, &self.ticket, &self.ask))
            .and_then(|r| r);
        let _ = self.reply.send(res);
    }
}

fn answer(st: &mut AuthorityState, ticket: &[u8; 32], ask: &VehicleAsk) -> Result<VehicleFrame> {
    let (player, _) = st
        .grants
        .authorize_any(ticket)
        .context("vehicle access denied")?;
    let feet = st.player_position(player).context("not placed yet")?;
    let now_ms = st.world.now_ms();
    let told = st.decks.untold(player);
    let mut frame = VehicleFrame {
        now_ms,
        dim: st.cur_dim.as_str().to_owned(),
        told,
        ..VehicleFrame::default()
    };
    let Some(yard) = st.decks.yard.as_mut() else {
        return Ok(frame);
    };
    if let Some(controls) = ask.controls {
        yard.steer(player, controls, now_ms);
    }
    let driving = yard.driven_by(player);
    frame.driving = driving.map(|k| k.0);
    frame.gauge = driving.map_or_else(Default::default, |k| yard.fleet.gauge(k, &yard.docked));
    let known: BTreeMap<u32, u64> = ask.known.iter().copied().collect();
    let mut near: Vec<_> = yard
        .fleet
        .keys()
        .filter_map(|key| {
            let pose = yard.fleet.pose(key)?;
            let away = (0..3)
                .map(|i| (pose.at[i] - f64::from(feet[i])).powi(2))
                .sum::<f64>()
                .sqrt();
            let at = pose.at.map(|v| v.floor() as i32);
            let seen = st
                .grants
                .authorize(ticket, BlockPos::new(at[0], at[1], at[2]).chunk());
            (away <= VEHICLE_RANGE && seen.is_some()).then_some((away, key, pose))
        })
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate(wire::MAX_VEHICLES);
    let mut room = wire::MAX_CELLS;
    for (_, key, pose) in near {
        let Some((revision, space)) = st.decks.craft(key) else {
            continue;
        };
        let stale = known.get(&key.0) != Some(&revision);
        let blocks = stale
            .then(|| wire::blocks_of(space, &st.block_names))
            // 近的先发，装不下的留到下一次。
            .filter(|b| b.cells.len() <= room);
        room -= blocks.as_ref().map_or(0, |b| b.cells.len());
        let Some(yard) = st.decks.yard.as_ref() else {
            break;
        };
        frame.vehicles.push(VehicleView {
            key: key.0,
            revision,
            core: yard.fleet.core(key).map(|p| [p.x, p.y, p.z]),
            heading: yard.fleet.heading(key).unwrap_or_default(),
            driver: yard.drivers.get(&key).map(|d| d.player.0),
            levers: yard
                .fleet
                .controls(key)
                .map_or([0.0; 3], |c| [c.throttle, c.steer, c.lift]),
            pose,
            blocks,
        });
    }
    Ok(frame)
}

impl AuthorityService {
    pub(crate) async fn respond_vehicles(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        let mut raw = Vec::new();
        reader
            .take(MAX_ASK as u64 + 1)
            .read_to_end(&mut raw)
            .await?;
        ensure!(raw.len() <= MAX_ASK, "vehicle request too large");
        self.check_player_access(&ticket)?;
        let ask = wire::decode_ask(&raw)?;
        let (reply, rx) = oneshot::channel();
        self.queue
            .request(SimRequest::VehicleQuery(Query { ticket, ask, reply }))?;
        let frame = rx.await.context("authority stopped")??;
        Ok(wire::encode_frame(&frame))
    }
}
