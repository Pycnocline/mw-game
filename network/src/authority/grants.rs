//! 实时权威服务端与场景同步共用的玩家票据授权表与身份策略。
//!
//! 区块访问由三层共同决定：动态访问策略（封禁、踢出、白名单）、静态授权（出生区块与
//! `region` 规则）和宿主维护的订阅代次。任何一层拒绝，请求都不能读取或修改区块。

mod open;
mod owner;
mod permissions;
mod region;
mod window;
use super::grants_policy::apply_directive;
use super::policy::SharedPolicy;
use anyhow::{bail, ensure, Context, Result};
use aws_lc_rs::digest::{digest, SHA256};
use mw_session::PlayerId;
use mw_world::ChunkPos;
pub use permissions::CommandPerm;
pub use region::{DEFAULT_SIM_DISTANCE, DEFAULT_VIEW, MAX_VIEW};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::{Arc, RwLock};

use crate::sync::{PartAccess, PartSubscriptions as Subscriptions};

pub use owner::OWNER;

/// 票据摘要类型（SHA-256）。
pub type TicketDigest = [u8; 32];

/// 计算原始 32 字节票据的 SHA-256 摘要，避免在授权表中明文保存票据。
pub fn hash_ticket(ticket: &TicketDigest) -> TicketDigest {
    digest(&SHA256, ticket)
        .as_ref()
        .try_into()
        .expect("SHA-256")
}

/// 维护玩家票据摘要、会话代次、区块集合、命令权限与动态访问策略的授权表。
///
/// 克隆共享同一运行期访问策略（管理员、封禁、踢出、白名单、显示名）和订阅代次。
#[derive(Clone, Debug, Default)]
pub struct AuthorityGrants {
    tickets: BTreeMap<TicketDigest, (PlayerId, u64)>,
    regions: region::Regions,
    command_perms: BTreeMap<PlayerId, BTreeSet<CommandPerm>>,
    visible: BTreeSet<(PlayerId, ChunkPos)>,
    subscriptions: Arc<RwLock<Subscriptions>>,
    pub(super) policy: SharedPolicy,
    open: Option<Arc<open::Open>>,
    /// 为真时进服回复不带世界种子。
    keeps_seed: bool,
}

impl AuthorityGrants {
    /// 创建空的授权表。
    pub fn new() -> Self {
        Self::default()
    }

    /// 进服回复带不带世界种子（默认带）：带上联机才画得出远处地形和俯视地图，
    /// 但改过客户端的人也能推算矿和遗迹的位置。开服前设。
    pub fn set_share_seed(&mut self, on: bool) {
        self.keeps_seed = !on;
    }

    pub(super) fn shares_seed(&self) -> bool {
        !self.keeps_seed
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
            if let ["region", args @ ..] = fields.as_slice() {
                grants.regions.add(args)?;
                continue;
            }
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
        grants.regions.validate(&players)?;
        for (player, p) in &grants.visible {
            ensure!(
                grants.ruled(*player, *p, false),
                "spawn grant intersects denied region"
            );
        }
        ensure!(
            grants.command_perms.keys().all(|p| players.contains_key(p)),
            "unknown command player"
        );
        // 管理员命令留下的封禁与白名单变更在授权文件之后重放，之后的变更继续写入同一日志。
        grants.keep_policy_log(path)?;
        Ok((version, grants))
    }

    /// 把运行期的封禁与白名单变更记到 `base` 旁的策略日志，并先重放已有内容。
    pub fn keep_policy_log(&self, base: &Path) -> Result<()> {
        let log = super::policy_log::path_for(base);
        super::policy_log::replay(self, &log)?;
        self.policy.set_log(log);
        Ok(())
    }

    /// 展示用姓名：未登记时显示玩家号。只用于显示，不参与授权或去重。
    pub(super) fn shown_name(&self, player: PlayerId) -> String {
        self.display_name(player)
            .unwrap_or_else(|| format!("玩家 {}", player.0))
    }

    /// 仅凭明文票据解析已验 `(PlayerId, generation)`，不做封禁/踢出/白名单过滤。
    pub(crate) fn resolve_ticket(&self, ticket: &TicketDigest) -> Option<(PlayerId, u64)> {
        let digest = hash_ticket(ticket);
        self.identify(&digest)
    }

    /// 授权表里的票据优先；否则是账号登录凭证，会话代次固定为 1。
    fn identify(&self, digest: &TicketDigest) -> Option<(PlayerId, u64)> {
        self.tickets.get(digest).copied().or_else(|| {
            let player = self.open.as_ref()?.directory.resolve(digest)?;
            Some((PlayerId(player), 1))
        })
    }

    /// 先把封禁或白名单变更写入策略日志，再改内存；写日志失败时命令整体失败。
    pub(crate) fn record_policy(&self, line: &str) -> Result<()> {
        self.policy.record(line)
    }

    /// 检查已验玩家当前是否未被封禁、未被踢出且满足白名单要求。
    pub fn check_allowed(&self, player: PlayerId) -> Result<()> {
        self.policy.check_allowed(player)
    }

    pub(super) fn still_visible(
        &self,
        digest: &TicketDigest,
        id: PlayerId,
        generation: u64,
        pos: ChunkPos,
    ) -> bool {
        self.identify(digest) == Some((id, generation)) && self.allowed(id, pos)
    }

    /// 校验明文票据、动态访问策略及指定区块访问权限。
    pub fn authorize(&self, ticket: &TicketDigest, pos: ChunkPos) -> Option<(PlayerId, u64)> {
        let (player, generation) = self.resolve_ticket(ticket)?;
        self.allowed(player, pos).then_some((player, generation))
    }

    /// 按命令种类鉴权：改区块的命令查该区块的订阅，只改自己背包的命令只验票据。
    pub fn authorize_cmd(
        &self,
        ticket: &TicketDigest,
        cmd: &super::AuthorityCommand,
    ) -> Option<(PlayerId, u64)> {
        match cmd.grant_chunk() {
            Some(pos) => self.authorize(ticket, pos),
            None => self.authorize_any(ticket),
        }
    }

    /// 玩家能否改这个区块：未被封禁、踢出或不在白名单，且在授权范围内。不看在线与订阅状态，
    /// 网页指令在玩家离线时也按它核对。
    pub(super) fn may_edit(&self, player: PlayerId, pos: ChunkPos) -> bool {
        self.policy.check_allowed(player).is_ok() && self.granted(player, pos)
    }

    fn granted(&self, player: PlayerId, pos: ChunkPos) -> bool {
        self.permits(player, pos, false)
    }

    fn allowed(&self, player: PlayerId, pos: ChunkPos) -> bool {
        self.subscription(player, pos).is_some()
    }

    /// 当前订阅代次。封禁、踢出冷却中或不在白名单的玩家没有任何订阅。
    pub(super) fn subscription(&self, player: PlayerId, pos: ChunkPos) -> Option<u64> {
        if self.policy.check_allowed(player).is_err() || !self.granted(player, pos) {
            return None;
        }
        let offset = self.regions.offset(player, pos, self.exact(player, pos))?;
        let guard = self.subscriptions.read().ok()?;
        match guard.authorize(player, pos, 0) {
            PartAccess::Granted(epoch) => epoch.checked_add(offset),
            PartAccess::NoAccess if guard.epoch(player, pos).is_none() => offset.checked_add(1),
            PartAccess::NoAccess | PartAccess::Stale => None,
        }
    }

    /// 在既有授权范围内撤销或恢复访问。共享克隆同步生效，代次只在权限改变时递增。
    pub fn set_visible(&self, player: PlayerId, pos: ChunkPos, visible: bool) -> Result<u64> {
        ensure!(self.granted(player, pos), "outside grant");
        let offset = self
            .regions
            .offset(player, pos, self.exact(player, pos))
            .context("outside view")?;
        let mut guard = self
            .subscriptions
            .write()
            .map_err(|_| anyhow::anyhow!("subscription lock"))?;
        ensure!(
            guard.epoch(player, pos) != Some(u64::MAX),
            "subscription exhausted"
        );
        if visible || guard.epoch(player, pos).is_none() {
            guard.grant(player, pos);
        }
        if !visible {
            guard.revoke(player, pos);
        }
        guard
            .epoch(player, pos)
            .and_then(|e| e.checked_add(offset))
            .context("missing subscription")
    }

    /// 校验明文票据与动态访问策略，不限定具体区块。
    pub fn authorize_any(&self, ticket: &TicketDigest) -> Option<(PlayerId, u64)> {
        let (player, generation) = self.resolve_ticket(ticket)?;
        self.policy.check_allowed(player).ok()?;
        Some((player, generation))
    }

    /// 返回授权表覆盖的全部去重区块坐标。
    pub fn positions(&self) -> BTreeSet<ChunkPos> {
        let open = self.open.iter().flat_map(|o| o.spawn.iter().copied());
        self.visible
            .iter()
            .map(|&(_, pos)| pos)
            .chain(open)
            .collect()
    }
}
