//! 管理员斜杠命令（`/kick`、`/ban`、`/unban`、`/whitelist`、`/explosives`）的解析与执行。
//!
//! 所有管理命令严格按数字 [`PlayerId`] 定位目标，绝不按显示名授权或匹配。

use super::policy::BlastAccess;
use super::srv_cmd::{ServerCommand, ServerCommandOutcome, ServerCommandReceipt};
use super::state::AuthorityState;
use anyhow::{bail, ensure, Result};
use mw_session::PlayerId;

/// 白名单管理子命令。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhitelistOp {
    /// 开启或关闭白名单检查。
    SetEnabled(bool),
    /// 将玩家编号加入白名单。
    Add(PlayerId),
    /// 将玩家编号移出白名单。
    Remove(PlayerId),
}

pub(super) fn parse_kick(args: &[&str]) -> Result<ServerCommand> {
    let Some((&id_str, reason_parts)) = args.split_first() else {
        bail!("usage: /kick <player_id> [reason]");
    };
    let target = parse_player_id(id_str)?;
    let reason = reason_parts.join(" ");
    Ok(ServerCommand::Kick { target, reason })
}

pub(super) fn parse_ban(args: &[&str]) -> Result<ServerCommand> {
    let Some((&id_str, reason_parts)) = args.split_first() else {
        bail!("usage: /ban <player_id> [reason]");
    };
    let target = parse_player_id(id_str)?;
    let reason = reason_parts.join(" ");
    Ok(ServerCommand::Ban { target, reason })
}

pub(super) fn parse_unban(args: &[&str]) -> Result<ServerCommand> {
    let &[id_str] = args else {
        bail!("usage: /unban <player_id>");
    };
    Ok(ServerCommand::Unban {
        target: parse_player_id(id_str)?,
    })
}

pub(super) fn parse_whitelist(args: &[&str]) -> Result<ServerCommand> {
    let op = match *args {
        ["on"] => WhitelistOp::SetEnabled(true),
        ["off"] => WhitelistOp::SetEnabled(false),
        ["add", id_str] => WhitelistOp::Add(parse_player_id(id_str)?),
        ["remove", id_str] => WhitelistOp::Remove(parse_player_id(id_str)?),
        _ => bail!("usage: /whitelist <on|off|add <player_id>|remove <player_id>>"),
    };
    Ok(ServerCommand::Whitelist(op))
}

pub(super) fn parse_explosives(args: &[&str]) -> Result<ServerCommand> {
    let &[access] = args else {
        bail!("usage: /explosives <off|admins|everyone>");
    };
    Ok(ServerCommand::Explosives(BlastAccess::parse(access)?))
}

fn parse_player_id(raw: &str) -> Result<PlayerId> {
    let id: u64 = raw.parse()?;
    ensure!(id > 0, "invalid player id");
    Ok(PlayerId(id))
}

fn evict_player(st: &mut AuthorityState, target: PlayerId) {
    st.sessions.force_close(target);
    st.srv_sessions.force_close(target);
    st.active_players.remove(&target);
}

pub(super) fn execute_admin(
    st: &mut AuthorityState,
    cmd: &ServerCommand,
) -> Result<ServerCommandReceipt> {
    let message = match cmd {
        ServerCommand::Kick { target, reason } => {
            st.grants.kick(*target);
            evict_player(st, *target);
            let msg = if reason.is_empty() {
                format!("kicked player #{}", target.0)
            } else {
                format!("kicked player #{}: {reason}", target.0)
            };
            let _ = st.chat.system_notice(msg.clone());
            msg
        }
        ServerCommand::Ban { target, reason } => {
            st.grants.record_policy(&format!("ban {}", target.0))?;
            st.grants.ban(*target);
            evict_player(st, *target);
            let msg = if reason.is_empty() {
                format!("banned player #{}", target.0)
            } else {
                format!("banned player #{}: {reason}", target.0)
            };
            let _ = st.chat.system_notice(msg.clone());
            msg
        }
        ServerCommand::Unban { target } => {
            st.grants.record_policy(&format!("unban {}", target.0))?;
            st.grants.unban(*target);
            format!("unbanned player #{}", target.0)
        }
        ServerCommand::Whitelist(op) => match *op {
            WhitelistOp::SetEnabled(on) => {
                st.grants
                    .record_policy(if on { "whitelist on" } else { "whitelist off" })?;
                st.grants.set_whitelist_enabled(on);
                if on {
                    "whitelist enabled".to_owned()
                } else {
                    "whitelist disabled".to_owned()
                }
            }
            WhitelistOp::Add(target) => {
                st.grants
                    .record_policy(&format!("whitelist add {}", target.0))?;
                st.grants.whitelist_add(target);
                format!("whitelisted player #{}", target.0)
            }
            WhitelistOp::Remove(target) => {
                st.grants
                    .record_policy(&format!("whitelist remove {}", target.0))?;
                st.grants.whitelist_remove(target);
                format!("removed player #{} from whitelist", target.0)
            }
        },
        ServerCommand::Explosives(access) => {
            let line = format!("explosives {}", access.as_str());
            st.grants.record_policy(&line)?;
            st.grants.set_blast_access(*access);
            line
        }
        _ => bail!("not an admin command"),
    };
    let rev = st.srv_world.admin_revision.saturating_add(1);
    st.srv_world.admin_revision = rev;
    Ok(ServerCommandReceipt {
        outcome: ServerCommandOutcome::Applied,
        revision: rev,
        chunk: None,
        message,
    })
}
