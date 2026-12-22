//! [`AuthorityGrants`] 的动态访问策略委托方法与授权文件扩展指令解析。

use super::grants::{AuthorityGrants, CommandPerm};
use super::policy::BlastAccess;
use anyhow::{ensure, Context, Result};
use mw_session::PlayerId;

impl AuthorityGrants {
    /// 设置绑定到已验玩家的显示名（显示名无任何授权作用）。
    pub fn set_display_name(&self, player: PlayerId, name: &str) -> Result<()> {
        self.policy.set_display_name(player, name)
    }

    /// 查询玩家显示名。
    pub fn display_name(&self, player: PlayerId) -> Option<String> {
        self.policy.display_name(player)
    }

    /// 设置或取消管理员身份。
    pub fn set_admin(&self, player: PlayerId, is_admin: bool) {
        self.policy.set_admin(player, is_admin);
    }

    /// 判断玩家是否为管理员。
    pub fn is_admin(&self, player: PlayerId) -> bool {
        self.policy.is_admin(player)
    }

    /// 踢出玩家：现有会话失效，[`KICK_COOLDOWN`](super::policy::KICK_COOLDOWN) 内拒绝重新接入，
    /// 之后可以正常重连。踢出不写入策略日志，服务端重启后自动解除。
    pub fn kick(&self, player: PlayerId) {
        self.policy.kick(player);
    }

    /// 按指定冷却时间踢出玩家（测试与运维脚本用）。
    pub fn kick_for(&self, player: PlayerId, cooldown: std::time::Duration) {
        self.policy.kick_for(player, cooldown);
    }

    /// 解除踢出状态，允许玩家重新发起请求。
    pub fn clear_kick(&self, player: PlayerId) {
        self.policy.clear_kick(player);
    }

    /// 判断玩家是否处于踢出状态。
    pub fn is_kicked(&self, player: PlayerId) -> bool {
        self.policy.is_kicked(player)
    }

    /// 封禁玩家（同时踢出并拒绝后续全部请求与重连）。
    pub fn ban(&self, player: PlayerId) {
        self.policy.ban(player);
    }

    /// 解除玩家封禁。
    pub fn unban(&self, player: PlayerId) {
        self.policy.unban(player);
    }

    /// 判断玩家是否处于封禁状态。
    pub fn is_banned(&self, player: PlayerId) -> bool {
        self.policy.is_banned(player)
    }

    /// 开关白名单门禁。
    pub fn set_whitelist_enabled(&self, enabled: bool) {
        self.policy.set_whitelist_enabled(enabled);
    }

    /// 查询白名单门禁是否开启。
    pub fn whitelist_enabled(&self) -> bool {
        self.policy.whitelist_enabled()
    }

    /// 将玩家加入白名单。
    pub fn whitelist_add(&self, player: PlayerId) {
        self.policy.whitelist_add(player);
    }

    /// 将玩家移出白名单。
    pub fn whitelist_remove(&self, player: PlayerId) {
        self.policy.whitelist_remove(player);
    }

    /// 判断玩家是否在白名单内。
    pub fn is_whitelisted(&self, player: PlayerId) -> bool {
        self.policy.is_whitelisted(player)
    }

    /// 设置谁能用炸药，立即生效。
    pub fn set_blast_access(&self, access: BlastAccess) {
        self.policy.set_blast_access(access);
    }

    /// 谁能用炸药。
    pub fn blast_access(&self) -> BlastAccess {
        self.policy.blast_access()
    }
}

pub(super) fn apply_directive(grants: &mut AuthorityGrants, fields: &[&str]) -> Result<bool> {
    match fields {
        ["allow", id, perms] => {
            let player = parse_player(id)?;
            for name in perms.split(',') {
                let perm = CommandPerm::parse(name)
                    .with_context(|| format!("unknown command permission: {name}"))?;
                grants.grant_command(player, perm);
            }
            Ok(true)
        }
        ["name", id, display] => {
            grants.set_display_name(parse_player(id)?, display)?;
            Ok(true)
        }
        ["admin", id] => {
            grants.set_admin(parse_player(id)?, true);
            Ok(true)
        }
        ["ban", id] => {
            grants.ban(parse_player(id)?);
            Ok(true)
        }
        ["whitelist", "on"] => {
            grants.set_whitelist_enabled(true);
            Ok(true)
        }
        ["whitelist", "off"] => {
            grants.set_whitelist_enabled(false);
            Ok(true)
        }
        ["explosives", access] => {
            grants.set_blast_access(BlastAccess::parse(access)?);
            Ok(true)
        }
        ["whitelist", id] => {
            grants.whitelist_add(parse_player(id)?);
            Ok(true)
        }
        _ => Ok(false),
    }
}

fn parse_player(raw: &str) -> Result<PlayerId> {
    let id = PlayerId(raw.parse()?);
    ensure!(id.0 != 0, "invalid player id");
    Ok(id)
}
