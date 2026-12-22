//! 库网写命令：下单与撤单。
//!
//! 与工厂窗口命令同一套顺序：先核对，写交接日志，再提交；提交不成作废日志并整条拒绝。
//! 回执的修订是提交后的库网修订。

use super::command::{AuthorityCommand, CommandReceipt};
use super::handoff::Ledger;
use super::state::AuthorityState;
use anyhow::{anyhow, bail, Result};
use mw_journal::Handoff;
use mw_session::{Digest, OpId, PlayerId};

/// 已通过票据与会话准入的库网命令。拒绝时状态未变，结论封存为未执行。
pub(super) fn run_vault_cmd(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    match run(st, ticket, who, cmd, now) {
        Ok(receipt) => {
            let saved = st
                .sessions
                .commit(player, op, receipt.encode().to_vec())
                .map_err(|_| anyhow!("session commit failed"));
            st.sessions.disconnected(player, now);
            saved?;
            Ok(receipt)
        }
        Err(_) => {
            let saved = st.seal_not_executed(player, op, digest, now);
            st.sessions.disconnected(player, now);
            saved?;
            Err(crate::RequestError::Rejected.into())
        }
    }
}

fn run(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    (player, op, digest): (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let AuthorityCommand::Vault { pos, op: action } = cmd else {
        bail!("not a vault command");
    };
    if !st.chests.containers.locks.allows(*pos, player.0) {
        bail!("容器已上锁");
    }
    st.ensure_player(player, ticket, now)?;
    if !super::factory_query::in_reach(st, player, *pos) {
        bail!("终端够不着");
    }
    let host = st
        .factory
        .as_ref()
        .ok_or_else(|| anyhow!("no factory line"))?;
    if !host.vault_ready(*pos) {
        bail!("终端不在线");
    }
    let receipt = CommandReceipt {
        chunk: cmd.chunk_pos(),
        revision: host.vault_rev() + 1,
        placements: 0,
    };
    let part = st
        .vault_part(*pos, action)
        .ok_or_else(|| anyhow!("no factory line"))?;
    let logged = st.log_parts(
        Ledger::Command,
        (player, op, now, digest),
        Handoff::None,
        vec![part],
        &receipt.encode(),
    )?;
    let host = st
        .factory
        .as_mut()
        .ok_or_else(|| anyhow!("no factory line"))?;
    if !host.vault_apply(*pos, action) {
        st.void_logged(logged, player, op, now);
        bail!("库网拒绝了这个操作");
    }
    Ok(receipt)
}
