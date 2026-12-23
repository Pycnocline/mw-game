//! 近战攻击生物：与挖掘等动作一样，被拒时把“未执行”封存在原操作号下，同号重放仍被拒，不会再打一次。
//! 打野生牲畜由畜牧接线处理，其余由选装的战斗接线核对与提交；两者都没有时一律拒绝。

use super::command::{AuthorityCommand, CommandReceipt};
use super::state::AuthorityState;
use anyhow::{anyhow, Result};
use mw_session::{Digest, OpId, PlayerId};

pub(super) fn run_attack(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    let who = (player, op, now, digest);
    let ran = super::husbandry::hunt::run(st, ticket, who, cmd)
        .unwrap_or_else(|| super::combat::attack::run(st, ticket, who, cmd));
    match ran {
        Ok(receipt) => {
            if !st.creative(player) {
                st.diets.record_activity(
                    player.0,
                    mw_mod_diet::Activity {
                        attacks: 1,
                        ..mw_mod_diet::Activity::default()
                    },
                );
            }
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

/// 喂工作犬：与攻击同样的会话收尾。
pub(super) fn run_feed(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    let done = super::combat::hound::feed(st, ticket, (player, op, now, digest), cmd);
    super::exec_life::settle(st, who, now, done)
}
