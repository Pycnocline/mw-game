//! 网页控制台在权威线程的接线：每刻发布地图列、`/webpair` 配对码。

use super::handoff::{split_output, Ledger};
use super::srv_cmd::{ServerCommandOutcome, ServerCommandReceipt};
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::web::{actor, Feed, Shared, WebReceipt};
use anyhow::{anyhow, Result};
use mw_camera::ActorKind;
use mw_journal::Record;
use mw_session::PlayerId;
use std::net::SocketAddr;
use std::sync::Arc;

/// 把网页控制台接到刚建好的权威状态上。没开网页控制台时什么都不做。
pub(super) fn attach(st: &mut AuthorityState, shared: Option<Arc<Shared>>) {
    let done = std::mem::take(&mut st.srv_world.web_done);
    let Some(shared) = shared else { return };
    shared.resume(&done);
    let reference = super::block_table::reference()
        .ok()
        .map(|r| r as &dyn mw_world::BlockRegistry);
    shared.set_block_names(st.block_names.clone());
    // 克隆的授权表共享同一份运行期策略，增撤管理员立即生效。
    let grants = st.grants.clone();
    shared.set_camera_viewers(move |account| grants.is_admin(PlayerId(account)));
    st.srv_world.web = Some(Feed::new(shared, &st.block_names, reference));
}

/// 重放时留下日志记录里的网页回执。
pub(super) fn collect(st: &mut AuthorityState, rec: &Record) -> Result<()> {
    let (ledger, _, bytes) = split_output(&rec.output)?;
    if ledger == Ledger::Web {
        let receipt = WebReceipt::decode(bytes)
            .ok_or_else(|| anyhow!("journal seq {}: bad web receipt", rec.seq))?;
        st.srv_world.web_done.push((rec.player, receipt));
    }
    Ok(())
}

impl AuthorityState {
    /// 每刻限量发布已加载区块的地表，并把在线玩家周围记入所属队伍的迷雾。
    /// 额外维度运行期间不发布：网页地图目前只有主世界。
    pub(super) fn step_web(&mut self) -> Result<()> {
        if self.srv_world.web.is_none() || !self.cur_dim.is_main() {
            return Ok(());
        }
        if let (Some(feed), Some(w)) = (self.srv_world.web.as_mut(), self.waypoints.as_ref()) {
            feed.marks(w.revision(), || w.web_marks());
        }
        if let (Some(feed), Some(c)) = (self.srv_world.web.as_mut(), self.claims.as_ref()) {
            feed.claims(c.revision(), || c.web_claims());
        }
        let players = self.online_positions();
        let Some((_, snap)) = self.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID) else {
            return Ok(());
        };
        if let Some(feed) = self.srv_world.web.as_mut() {
            feed.tick(&snap.chunks, &players);
            if let Some(factory) = &self.factory {
                // 别的维度里的玩家和生物不进主世界的画面。
                let here = players
                    .iter()
                    .filter(|(id, _)| self.dims.current(*id).dim == self.cur_dim)
                    .map(|&(_, p)| actor(p, ActorKind::Player));
                let actors: Vec<_> = here
                    .chain(
                        self.wildlife
                            .active_feet()
                            .map(|p| actor(p, ActorKind::Creature(0))),
                    )
                    .collect();
                feed.publish_cameras(factory.state(), factory.clock_ms(), &snap.chunks, &actors);
            }
        }
        self.run_web_jobs();
        self.publish_web_orders();
        self.run_web_snapshots();
        Ok(())
    }
}

/// `/webpair`：给发令玩家发一个 5 分钟内有效的配对码。
pub(super) fn run_webpair(
    st: &mut AuthorityState,
    player: PlayerId,
) -> Result<ServerCommandReceipt> {
    let feed = st
        .srv_world
        .web
        .as_ref()
        .ok_or_else(|| anyhow!("web console is not enabled"))?;
    let code = feed.shared().issue_code(player.0).map_err(|e| anyhow!(e))?;
    Ok(ServerCommandReceipt {
        outcome: ServerCommandOutcome::Applied,
        revision: 0,
        chunk: None,
        message: format!("web pairing code {code} (valid 5 minutes, one use)"),
    })
}

impl super::AuthorityService {
    /// 网页控制台实际监听的地址；没开则为 `None`。
    pub fn web_addr(&self) -> Option<SocketAddr> {
        self.web.as_ref().map(|w| w.addr())
    }
}
