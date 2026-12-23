//! 命令执行入口的日志挂钩：执行代码只调这几个方法，不直接碰日志文件。

use super::handoff::{AppliedOp, Ledger};
use super::recovery::NOT_EXECUTED;
use super::state::AuthorityState;
use anyhow::{anyhow, Result};
use mw_journal::{DomainStage, Handoff};
use mw_mod_player::PlayerStage;
use mw_runtime::action::Stage;
use mw_session::{Digest, OpId, PlayerId};

/// 一次提交的日志句柄：记录序号，提交失败时用来作废。
pub(super) struct Logged(Option<u64>);

impl AuthorityState {
    pub(super) fn empty_logged(&self) -> Logged {
        Logged(None)
    }
    /// 成功操作先落日志。没有日志（测试宿主）时直接放行。失败则调用方不得提交。
    ///
    /// 重放先把工厂推进到记录的时刻再重做，所以时刻一律换成世界时钟：调用方手里的多是开服以来的
    /// 真实时间，和世界时钟差多少，机器就会少做或多做多少，取走成品的记录便重做不了。
    pub(super) fn log_applied(&mut self, op: &AppliedOp<'_>) -> Result<Logged> {
        let now_ms = self.world.now_ms();
        match self.handoff.as_mut() {
            Some(log) => Ok(Logged(Some(log.applied(&AppliedOp {
                now_ms,
                ..op.clone()
            })?))),
            None => Ok(Logged(None)),
        }
    }

    /// 日志已写但世界提交失败：写作废标记，恢复时跳过该条。
    pub(super) fn void_logged(&mut self, logged: Logged, player: PlayerId, op: OpId, _now: u64) {
        let now = self.world.now_ms();
        if let (Some(log), Logged(Some(seq))) = (self.handoff.as_mut(), logged) {
            // 作废标记写不进去时服务无法保证重放正确，停在这里比悄悄继续安全。
            log.voided(player.0, op.0, now, seq)
                .expect("journal void marker");
        }
    }

    /// 封存“未执行”：先写日志，再把结论放进会话账本，同号重放仍被拒。
    pub(super) fn seal_not_executed(
        &mut self,
        player: PlayerId,
        op: OpId,
        digest: Digest,
        _now: u64,
    ) -> Result<()> {
        let now = self.world.now_ms();
        if let Some(log) = self.handoff.as_mut() {
            if let Err(e) = log.sealed(player.0, op.0, now, digest) {
                self.sessions.abort(player, op);
                return Err(e);
            }
        }
        self.sessions
            .commit(player, op, NOT_EXECUTED.to_vec())
            .map_err(|_| anyhow!("session commit failed"))
    }

    /// 玩家域的一条日志描述。`revs` 是跨重启稳定的 `(提交前, 提交后)` 修订。
    pub(super) fn player_record(
        who: (PlayerId, OpId, u64, Digest),
        handoff: Handoff,
        revs: (u64, u64),
        stage: Vec<u8>,
        receipt: &[u8],
    ) -> AppliedOp<'_> {
        let part = Part {
            name: <mw_mod_player::PlayerDomain as mw_runtime::Domain>::ID.to_owned(),
            pre: revs.0,
            post: revs.1,
            stage,
        };
        Self::record(Ledger::Command, who, handoff, vec![part], receipt)
    }

    fn record(
        ledger: Ledger,
        who: (PlayerId, OpId, u64, Digest),
        handoff: Handoff,
        parts: Vec<Part>,
        receipt: &[u8],
    ) -> AppliedOp<'_> {
        let (player, op, now, digest) = who;
        AppliedOp {
            player: player.0,
            op: op.0,
            now_ms: now,
            ledger,
            digest,
            handoff,
            pre: parts.iter().map(|p| (p.name.clone(), p.pre)).collect(),
            domains: parts
                .into_iter()
                .map(|p| DomainStage {
                    name: p.name,
                    post_rev: p.post,
                    stage: p.stage,
                })
                .collect(),
            receipt,
        }
    }

    /// 玩家差量对应的一部分；差量为空（不改修订）时没有。
    pub(super) fn player_part(&self, player: PlayerId, stage: &PlayerStage) -> Option<Part> {
        if Stage::is_empty(stage) {
            return None;
        }
        let pre = self.players.stable_rev(player);
        Some(Part {
            name: <mw_mod_player::PlayerDomain as mw_runtime::Domain>::ID.to_owned(),
            pre,
            post: pre + 1,
            stage: Stage::encode(stage),
        })
    }

    /// 世界域（地形、掉落等）的一部分：一次 `World::submit` 使修订加一。
    ///
    /// `stage` 字节 = 世界写者 `u64` + 世界操作号 `u64` + 载荷，重放用同一写者重做，
    /// 世界账本里的去重记录与崩溃前一致。
    pub(super) fn world_part(&self, name: &str, writer: (u64, u64), payload: &[u8]) -> Part {
        let pre = self.world.revision(name).unwrap_or(0);
        let mut stage = writer.0.to_le_bytes().to_vec();
        stage.extend_from_slice(&writer.1.to_le_bytes());
        if name == mw_mod_drops::DROPS_ID {
            super::drop_replay::header(self, &mut stage);
        }
        stage.extend_from_slice(payload);
        Part {
            name: super::state::qualify(name, &self.cur_dim),
            pre,
            post: pre + 1,
            stage,
        }
    }

    /// 多域操作先落日志：各域的提交前、提交后修订与暂存字节，加上回执。
    pub(super) fn log_parts(
        &mut self,
        ledger: Ledger,
        who: (PlayerId, OpId, u64, Digest),
        handoff: Handoff,
        parts: Vec<Part>,
        receipt: &[u8],
    ) -> Result<Logged> {
        self.log_applied(&Self::record(ledger, who, handoff, parts, receipt))
    }
}

/// 日志里一个域的变化。
pub(super) struct Part {
    pub(super) name: String,
    pub(super) pre: u64,
    pub(super) post: u64,
    pub(super) stage: Vec<u8>,
}
