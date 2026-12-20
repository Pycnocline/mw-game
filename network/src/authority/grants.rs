//! 实时权威服务端与场景同步共用的玩家票据授权表。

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
        }
    }
}

/// 维护玩家票据摘要、会话代次、区块集合与命令权限的授权表。
#[derive(Clone, Debug, Default)]
pub struct AuthorityGrants {
    tickets: BTreeMap<TicketDigest, (PlayerId, u64)>,
    visible: BTreeSet<(PlayerId, ChunkPos)>,
    command_perms: BTreeMap<PlayerId, BTreeSet<CommandPerm>>,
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

    /// 从文本授权文件解析 `(初始修订号, AuthorityGrants)`。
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
            if let Some(rest) = fields.strip_prefix(&["allow"]) {
                let &[id, perms] = rest else {
                    bail!("expected: allow <player> <perm1,perm2,...>");
                };
                let player = PlayerId(id.parse()?);
                ensure!(player.0 != 0, "invalid player id");
                for name in perms.split(',') {
                    let perm = CommandPerm::parse(name)
                        .with_context(|| format!("unknown command permission: {name}"))?;
                    grants.grant_command(player, perm);
                }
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
        Ok((version, grants))
    }

    /// 授予指定玩家某项服务端命令权限。
    pub fn grant_command(&mut self, player: PlayerId, perm: CommandPerm) {
        self.command_perms.entry(player).or_default().insert(perm);
    }

    /// 批量授予指定玩家多项服务端命令权限。
    pub fn grant_commands(
        &mut self,
        player: PlayerId,
        perms: impl IntoIterator<Item = CommandPerm>,
    ) {
        self.command_perms.entry(player).or_default().extend(perms);
    }

    /// 检查玩家是否拥有指定服务端命令权限（默认拒绝）。
    pub fn has_command(&self, player: PlayerId, perm: CommandPerm) -> bool {
        self.command_perms
            .get(&player)
            .is_some_and(|set| set.contains(&perm))
    }

    /// 返回玩家当前已获授的全部服务端命令权限。
    pub fn allowed_commands(&self, player: PlayerId) -> BTreeSet<CommandPerm> {
        self.command_perms.get(&player).cloned().unwrap_or_default()
    }

    /// 校验明文票据并检查其是否拥有指定区块的访问权限。
    pub fn authorize(&self, ticket: &TicketDigest, pos: ChunkPos) -> Option<(PlayerId, u64)> {
        let &(player, generation) = self.tickets.get(&hash_ticket(ticket))?;
        self.visible
            .contains(&(player, pos))
            .then_some((player, generation))
    }

    /// 校验明文票据是否属于任意已登记的授权玩家，不限定具体区块。
    pub fn authorize_any(&self, ticket: &TicketDigest) -> Option<(PlayerId, u64)> {
        self.tickets.get(&hash_ticket(ticket)).copied()
    }

    /// 返回授权表覆盖的全部去重区块坐标。
    pub fn positions(&self) -> BTreeSet<ChunkPos> {
        self.visible.iter().map(|&(_, pos)| pos).collect()
    }
}
