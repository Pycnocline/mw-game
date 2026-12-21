//! 网页指令在权威线程的执行：以配对玩家的身份，玩家离线也行。
//!
//! 网页指令没有会话，不能走玩家命令的触达与视线核对，所以走 `mw_actions::factory::run_factory_web`，
//! 只放行选配方和 `route:` 设置。授权按玩家核对：要有 `web` 命令权限、未被封禁或踢出，且目标格所在
//! 区块在该玩家的写授权内。通过后与玩家命令一样先写交接日志、再提交工厂域；日志记录用玩家编号和
//! 递增的网页操作号，回执留空，所以崩溃重放只重做工厂域差量，结果与在线执行一致。

use super::grants::CommandPerm;
use super::handoff::Ledger;
use super::state::AuthorityState;
use crate::web::{Action, Job};
use anyhow::{anyhow, bail, Result};
use mw_actions::factory::run_factory_web;
use mw_journal::Handoff;
use mw_mod_factory::{FactoryOp, Kind};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{BlockPos, ChunkPos, CHUNK_SIZE};
use serde_json::{json, Value};
use std::sync::atomic::Ordering;

fn chunk_of(pos: [i32; 3]) -> ChunkPos {
    ChunkPos::new(
        pos[0].div_euclid(CHUNK_SIZE),
        pos[1].div_euclid(CHUNK_SIZE),
        pos[2].div_euclid(CHUNK_SIZE),
    )
}

impl AuthorityState {
    /// 每刻执行网页排进来的指令，并回复等待的网关线程。
    pub(super) fn run_web_jobs(&mut self) {
        let Some(jobs) = self.srv_world.web.as_ref().map(|w| w.shared().ops().take()) else {
            return;
        };
        for job in jobs {
            if job.abandoned.load(Ordering::SeqCst) {
                continue;
            }
            let result = self.run_web_job(&job).map_err(|e| e.to_string());
            let _ = job.reply.send(result);
        }
    }

    pub(in crate::authority) fn run_web_job(&mut self, job: &Job) -> Result<Value> {
        let player = PlayerId(job.player);
        if !self.grants.has_command(player, CommandPerm::Web) {
            bail!("no_access");
        }
        match &job.action {
            Action::Op(op) => {
                self.web_apply(player, op.clone())?;
                Ok(json!({"pos": op.pos, "item": op.item}))
            }
            Action::Target { node, item, keep } => self.web_target(player, *node, item, *keep),
        }
    }

    /// 维持目标：同物品的旧维持模块先拆掉再装新的；装失败则装回原来的。
    fn web_target(
        &mut self,
        player: PlayerId,
        node: [i32; 3],
        item: &str,
        keep: u32,
    ) -> Result<Value> {
        let at = BlockPos::new(node[0], node[1], node[2]);
        let lines = self
            .factory
            .as_ref()
            .ok_or_else(|| anyhow!("not_supported"))?
            .config_lines(at);
        let prefix = format!("route:add:maintain:{item}:");
        let adds: Vec<&String> = lines
            .iter()
            .filter(|l| l.starts_with("route:add:"))
            .collect();
        let old = adds.iter().position(|l| l.starts_with(&prefix));
        let old_line = old.map(|i| adds[i].clone());
        let configure = |spec: String| FactoryOp {
            kind: Kind::Configure,
            pos: node,
            item: spec,
            n: 1,
        };
        if let Some(i) = old {
            self.web_apply(player, configure(format!("route:del:{i}")))?;
        }
        if let Err(e) = self.web_apply(player, configure(format!("{prefix}{keep}"))) {
            if let Some(line) = old_line {
                let _ = self.web_apply(player, configure(line));
            }
            return Err(e);
        }
        Ok(json!({"node": node, "item": item, "keep_at_least": keep}))
    }

    fn next_web_op(&mut self) -> u64 {
        self.srv_world.web_ops += 1;
        self.srv_world.web_ops
    }

    /// 核对授权、规则，先写日志再提交工厂域。失败时状态不变。
    fn web_apply(&mut self, player: PlayerId, op: FactoryOp) -> Result<u64> {
        if !self.grants.may_edit(player, chunk_of(op.pos)) {
            bail!("no_access");
        }
        let host = self
            .factory
            .as_ref()
            .ok_or_else(|| anyhow!("not_supported"))?;
        let stage = run_factory_web(&host.view(), op).map_err(|_| anyhow!("refused"))?;
        let Some(part) = self.factory_part(&stage) else {
            bail!("unchanged");
        };
        let (now, web_op) = (self.world.now_ms(), self.next_web_op());
        let who = (player, OpId(web_op), now, Digest(0));
        let logged = self.log_parts(Ledger::Server, who, Handoff::None, vec![part], &[])?;
        let host = self
            .factory
            .as_mut()
            .ok_or_else(|| anyhow!("not_supported"))?;
        if let Err(e) = host.commit(&stage) {
            self.void_logged(logged, player, OpId(web_op), now);
            return Err(e);
        }
        Ok(self.factory.as_ref().map_or(0, |h| h.rev()))
    }
}
