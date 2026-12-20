//! `/kill`：让发令玩家自己死亡。体征域判死，遗物编排与提交见 `death` 与 `death_commit`。
//!
//! 只作用于发令玩家自己，所以日志记录的归属、玩家域与体征域都是同一名玩家，重放不会错配。
//! 回执在提交前由计划确定：修订是体征域的稳定修订加一，目标区块是遗物箱所在区块（没放箱为空）。
//! 已死亡的玩家再 `/kill` 被拒，不进日志；同一操作号重试由管理命令账本原样回放。

use super::command::chunk_of_block;
use super::handoff::Ledger;
use super::srv_cmd::{ServerCommandOutcome, ServerCommandReceipt};
use super::state::AuthorityState;
use anyhow::{Context, Result};
use mw_mod_vitals::DamageSource;
use mw_session::{Digest, OpId, PlayerId};

pub(super) fn run_kill(
    st: &mut AuthorityState,
    player: PlayerId,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
) -> Result<ServerCommandReceipt> {
    st.ensure_player(player, ticket, who.2)?;
    let health = st.vitals.rec(player.0).context("vitals missing")?.health();
    let plan = st.plan_hurt(player, health.max(1), DamageSource::Command)?;
    let notice = plan.notice;
    let message = match notice {
        Some(n) => format!(
            "killed, death {} relic {} moved {}",
            n.seq,
            n.relic.map_or_else(
                || "none".to_owned(),
                |p| format!("{} {} {}", p[0], p[1], p[2])
            ),
            n.moved
        ),
        None => "killed".to_owned(),
    };
    let receipt = ServerCommandReceipt {
        outcome: ServerCommandOutcome::Applied,
        revision: st.vitals.stable_rev(player.0) + 1,
        chunk: notice.and_then(|n| n.relic).map(|p| chunk_of_block(&p)),
        message,
    };
    st.commit_hurt(plan, who, Ledger::Server, &receipt.encode()?)?;
    Ok(receipt)
}
