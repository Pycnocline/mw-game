//! 给网页离线预演拍工厂快照。快照含整个维度的工厂状态，所以只给对每一个工厂区块
//! 都有写授权的玩家，避免把别人的库存带出去。

use super::factory::chest_source::ServerChests;
use super::grants::CommandPerm;
use super::state::AuthorityState;
use anyhow::{anyhow, bail, Result};
use mw_session::PlayerId;

impl AuthorityState {
    /// 每刻答复排队的快照请求。
    pub(super) fn run_web_snapshots(&mut self) {
        let Some(jobs) = self
            .srv_world
            .web
            .as_ref()
            .map(|w| w.shared().snapshots().take())
        else {
            return;
        };
        for job in jobs {
            let result = self
                .web_snapshot(PlayerId(job.player))
                .map_err(|e| e.to_string());
            let _ = job.reply.send(result);
        }
    }

    pub(in crate::authority) fn web_snapshot(&mut self, player: PlayerId) -> Result<Vec<u8>> {
        if !self.grants.has_command(player, CommandPerm::Web) {
            bail!("no_access");
        }
        let host = self
            .factory
            .as_mut()
            .ok_or_else(|| anyhow!("not_supported"))?;
        if !host
            .factory_chunks()
            .into_iter()
            .all(|c| self.grants.may_edit(player, c))
        {
            bail!("partial_access");
        }
        let snapshot = host.rehearsal_snapshot(&ServerChests(&mut self.chests.containers))?;
        Ok(snapshot.encode())
    }
}
