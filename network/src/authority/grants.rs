//! 实时权威服务端与场景同步共用的玩家票据授权表与身份策略。

use super::grants_policy::apply_directive;
use super::policy::SharedPolicy;
use anyhow::{bail, ensure, Context, Result};
use aws_lc_rs::digest::{digest, SHA256};
use mw_session::PlayerId;
use mw_world::ChunkPos;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// 票据摘要类型（SHA-256）。
pub type TicketDigest = [u8; 32];

/// 计算原始 32 字节票据的 SHA-256 摘要，避免在授权表中明文保存票据。
pub fn hash_ticket(ticket: &TicketDigest) -> TicketDigest {
    digest(&SHA256, ticket)
        .as_ref()
        .try_into()
        .expect("SHA-256")
}

/// 服务端斜杠命令权限项，默认全部拒绝（最小权限）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CommandPerm {
    /// `/setblock` 放置或替换方块。
    SetBlock,
    /// `/give` 请求发放物品。
    Give,
    /// `/tp` 传送坐标。
    Tp,
    /// `/time` 查看或调整世界时间。
    Time,
    /// `/weather` 调整世界天气。
    Weather,
    /// 管理员命令（`/kick`、`/ban`、`/unban`、`/whitelist`）。
    Admin,
}

impl CommandPerm {
    /// 从权限名称解析命令权限项。
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "setblock" => Some(Self::SetBlock),
            "give" => Some(Self::Give),
            "tp" => Some(Self::Tp),
            "time" => Some(Self::Time),
            "weather" => Some(Self::Weather),
            "admin" => Some(Self::Admin),
            _ => None,
        }
    }

    /// 返回规范权限名称。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SetBlock => "setblock",
            Self::Give => "give",
            Self::Tp => "tp",
            Self::Time => "time",
            Self::Weather => "weather",
            Self::Admin => "admin",
        }
    }
}

/// 维护玩家票据摘要、会话代次、区块集合、命令权限与动态访问策略的授权表。
///
/// 克隆共享同一运行期访问策略（管理员、封禁、踢出、白名单、显示名）。
#[derive(Clone, Debug, Default)]
pub struct AuthorityGrants {
    tickets: BTreeMap<TicketDigest, (PlayerId, u64)>,
    visible: BTreeSet<(PlayerId, ChunkPos)>,
    command_perms: BTreeMap<PlayerId, BTreeSet<CommandPerm>>,
    pub(super) policy: SharedPolicy,
}

impl AuthorityGrants {
    /// 创建空的授权表。
    pub fn new() -> Self {
        Self::default()
    }

    /// 登记一条玩家票据摘要及其可访问的区块坐标。
    pub fn grant(
        &mut self,
        ticket_sha256: TicketDigest,
        player: PlayerId,
        generation: u64,
        pos: ChunkPos,
    ) -> Result<()> {
        ensure!(
            player.0 != 0 && generation > 0 && ticket_sha256 != hash_ticket(&[0; 32]),
            "invalid grant"
        );
        let entry = (player, generation);
        ensure!(
            self.tickets
                .insert(ticket_sha256, entry)
                .is_none_or(|old| old == entry),
            "ambiguous player ticket"
        );
        self.visible.insert((player, pos));
        Ok(())
    }

    /// 从文本授权文件解析 `(初始修订号, AuthorityGrants)`，完全兼容旧格式。
    pub fn from_access_file(path: &Path) -> Result<(u64, Self)> {
        let text = fs::read_to_string(path)?;
        let mut lines = text
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.starts_with('#'));
        let version: u64 = lines
            .next()
            .and_then(|line| line.strip_prefix("revision "))
            .context("missing scene revision")?
            .parse()?;
        ensure!(version > 0, "invalid scene revision");
        let mut grants = Self::new();
        let mut players = BTreeMap::new();
        for line in lines {
            let fields: Vec<_> = line.split_ascii_whitespace().collect();
            if apply_directive(&mut grants, &fields)? {
                continue;
            }
            let &[token, id, generation, x, y, z] = fields.as_slice() else {
                bail!("expected ticket SHA-256, player, generation and three chunk coordinates");
            };
            ensure!(
                token.len() == 64 && token.is_ascii(),
                "invalid ticket digest"
            );
            let mut key = [0u8; 32];
            for (i, byte) in key.iter_mut().enumerate() {
                *byte = u8::from_str_radix(&token[i * 2..i * 2 + 2], 16)?;
            }
            let player = PlayerId(id.parse()?);
            let generation: u64 = generation.parse()?;
            ensure!(
                players.insert(player, key).is_none_or(|old| old == key),
                "ambiguous player ticket"
            );
            grants.grant(
                key,
                player,
                generation,
                ChunkPos::new(x.parse()?, y.parse()?, z.parse()?),
            )?;
        }
        ensure!(!grants.visible.is_empty(), "access list is empty");
        // 管理员命令留下的封禁与白名单变更在授权文件之后重放，之后的变更继续写入同一日志。
        let log = super::policy_log::path_for(path);
        super::policy_log::replay(&grants, &log)?;
        grants.policy.set_log(log);
        Ok((version, grants))
    }

    /// 授予指定玩家某项服务端命令权限。
    pub fn grant_command(&mut self, player: PlayerId, perm: CommandPerm) {
        self.command_perms.entry(player).or_default().insert(perm);
        if perm == CommandPerm::Admin {
            self.policy.set_admin(player, true);
        }
    }

    /// 批量授予指定玩家多项服务端命令权限。
    pub fn grant_commands(
        &mut self,
        player: PlayerId,
        perms: impl IntoIterator<Item = CommandPerm>,
    ) {
        for perm in perms {
            self.grant_command(player, perm);
        }
    }

    /// 检查玩家是否拥有指定服务端命令权限（默认拒绝；管理员权限须经 `admin` 集合核验）。
    pub fn has_command(&self, player: PlayerId, perm: CommandPerm) -> bool {
        if perm == CommandPerm::Admin {
            return self.policy.is_admin(player);
        }
        self.command_perms
            .get(&player)
            .is_some_and(|set| set.contains(&perm))
    }

    /// 返回玩家当前已获授的全部服务端命令权限。
    pub fn allowed_commands(&self, player: PlayerId) -> BTreeSet<CommandPerm> {
        let mut perms = self.command_perms.get(&player).cloned().unwrap_or_default();
        if self.policy.is_admin(player) {
            perms.insert(CommandPerm::Admin);
        }
        perms
    }

    /// 仅凭明文票据解析已验 `(PlayerId, generation)`，不做封禁/踢出/白名单过滤。
    pub(crate) fn resolve_ticket(&self, ticket: &TicketDigest) -> Option<(PlayerId, u64)> {
        self.tickets.get(&hash_ticket(ticket)).copied()
    }

    /// 先把封禁或白名单变更写入策略日志，再改内存；写日志失败时命令整体失败。
    pub(crate) fn record_policy(&self, line: &str) -> Result<()> {
        self.policy.record(line)
    }

    /// 检查已验玩家当前是否未被封禁、未被踢出且满足白名单要求。
    pub fn check_allowed(&self, player: PlayerId) -> Result<()> {
        self.policy.check_allowed(player)
    }

    /// 校验明文票据、动态访问策略及指定区块访问权限。
    pub fn authorize(&self, ticket: &TicketDigest, pos: ChunkPos) -> Option<(PlayerId, u64)> {
        let (player, generation) = self.resolve_ticket(ticket)?;
        self.policy.check_allowed(player).ok()?;
        self.visible
            .contains(&(player, pos))
            .then_some((player, generation))
    }

    /// 校验明文票据与动态访问策略，不限定具体区块。
    pub fn authorize_any(&self, ticket: &TicketDigest) -> Option<(PlayerId, u64)> {
        let (player, generation) = self.resolve_ticket(ticket)?;
        self.policy.check_allowed(player).ok()?;
        Some((player, generation))
    }

    /// 返回授权表覆盖的全部去重区块坐标。
    pub fn positions(&self) -> BTreeSet<ChunkPos> {
        self.visible.iter().map(|&(_, pos)| pos).collect()
    }
}
