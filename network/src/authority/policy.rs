//! 绑定在已验 [`PlayerId`] 上的运行期身份与访问策略（显示名、管理员、封禁、踢出、白名单）。
//!
//! 显示名仅用于展示，**绝不参与任何鉴权判断**。

use anyhow::{bail, ensure, Result};
use mw_session::PlayerId;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::time::{Duration, Instant};

/// 被踢出的玩家在这段时间内不能重新接入。客户端断线后会自动重连，没有冷却踢出就没有效果。
pub const KICK_COOLDOWN: Duration = Duration::from_secs(30);

/// 玩家显示名允许的最大 UTF-8 字节长度。
pub const MAX_DISPLAY_NAME_BYTES: usize = 64;

/// 校验玩家显示名：须为非空、无空白或控制字符且不超过 [`MAX_DISPLAY_NAME_BYTES`] 的 UTF-8。
pub fn validate_display_name(raw: &str) -> Result<String> {
    let name = raw.trim();
    ensure!(
        !name.is_empty() && name.len() <= MAX_DISPLAY_NAME_BYTES,
        "display name length out of range"
    );
    ensure!(
        !name.bytes().any(|b| b <= 0x20 || b == 0x7f),
        "display name contains whitespace or control characters"
    );
    // 显示名还要随玩家互见帧下发，须满足线上编码的姓名字符集。
    ensure!(
        mw_wire::valid_player_name(name),
        "display name contains unsupported characters"
    );
    Ok(name.to_owned())
}

/// 服务器里谁能摆放和点燃炸药。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BlastAccess {
    /// 谁都不能，正在烧的引信也作废。
    Off,
    /// 只有管理员。没写设置时按这一档。
    #[default]
    Admins,
    /// 所有人，仍只能炸到自己有编辑权的地方。
    Everyone,
}

impl BlastAccess {
    /// 授权文件、策略日志与 `/explosives` 命令里的写法。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Admins => "admins",
            Self::Everyone => "everyone",
        }
    }

    /// [`Self::as_str`] 的逆。
    pub fn parse(raw: &str) -> Result<Self> {
        [Self::Off, Self::Admins, Self::Everyone]
            .into_iter()
            .find(|a| a.as_str() == raw)
            .ok_or_else(|| anyhow::anyhow!("expected off, admins or everyone, got {raw}"))
    }
}

#[derive(Clone, Debug, Default)]
struct Inner {
    display_names: BTreeMap<PlayerId, String>,
    admins: BTreeSet<PlayerId>,
    banned: BTreeSet<PlayerId>,
    kicked: BTreeMap<PlayerId, Instant>,
    whitelist_enabled: bool,
    whitelist: BTreeSet<PlayerId>,
    blast: BlastAccess,
    host: Option<(PlayerId, bool)>,
    log: Option<PathBuf>,
}

/// 跨网络线程、模拟线程与场景同步服务共享的实时访问策略句柄。
#[derive(Clone, Debug, Default)]
pub(crate) struct SharedPolicy(Arc<RwLock<Inner>>);

impl SharedPolicy {
    fn read(&self) -> RwLockReadGuard<'_, Inner> {
        self.0.read().unwrap_or_else(|e| e.into_inner())
    }

    fn write(&self) -> RwLockWriteGuard<'_, Inner> {
        self.0.write().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn set_display_name(&self, player: PlayerId, name: &str) -> Result<()> {
        let valid = validate_display_name(name)?;
        self.write().display_names.insert(player, valid);
        Ok(())
    }

    pub(crate) fn display_name(&self, player: PlayerId) -> Option<String> {
        self.read().display_names.get(&player).cloned()
    }

    pub(crate) fn set_admin(&self, player: PlayerId, is_admin: bool) {
        let mut st = self.write();
        if is_admin {
            st.admins.insert(player);
        } else {
            st.admins.remove(&player);
        }
    }

    pub(crate) fn set_host(&self, player: PlayerId, cheats: bool) {
        self.write().host = Some((player, cheats));
    }

    pub(crate) fn host(&self) -> Option<(PlayerId, bool)> {
        self.read().host
    }

    pub(crate) fn is_admin(&self, player: PlayerId) -> bool {
        self.read().admins.contains(&player)
    }

    pub(crate) fn kick(&self, player: PlayerId) {
        self.kick_for(player, KICK_COOLDOWN);
    }

    pub(crate) fn kick_for(&self, player: PlayerId, cooldown: Duration) {
        self.write()
            .kicked
            .insert(player, Instant::now() + cooldown);
    }

    pub(crate) fn clear_kick(&self, player: PlayerId) {
        self.write().kicked.remove(&player);
    }

    pub(crate) fn is_kicked(&self, player: PlayerId) -> bool {
        self.read()
            .kicked
            .get(&player)
            .is_some_and(|&until| Instant::now() < until)
    }

    pub(crate) fn ban(&self, player: PlayerId) {
        let mut st = self.write();
        st.banned.insert(player);
    }

    pub(crate) fn unban(&self, player: PlayerId) {
        let mut st = self.write();
        st.banned.remove(&player);
        st.kicked.remove(&player);
    }

    pub(crate) fn is_banned(&self, player: PlayerId) -> bool {
        self.read().banned.contains(&player)
    }

    pub(crate) fn set_whitelist_enabled(&self, enabled: bool) {
        self.write().whitelist_enabled = enabled;
    }

    pub(crate) fn whitelist_enabled(&self) -> bool {
        self.read().whitelist_enabled
    }

    pub(crate) fn whitelist_add(&self, player: PlayerId) {
        self.write().whitelist.insert(player);
    }

    pub(crate) fn whitelist_remove(&self, player: PlayerId) {
        self.write().whitelist.remove(&player);
    }

    pub(crate) fn is_whitelisted(&self, player: PlayerId) -> bool {
        self.read().whitelist.contains(&player)
    }

    pub(crate) fn set_blast_access(&self, access: BlastAccess) {
        self.write().blast = access;
    }

    pub(crate) fn blast_access(&self) -> BlastAccess {
        self.read().blast
    }

    pub(crate) fn set_log(&self, path: PathBuf) {
        self.write().log = Some(path);
    }

    /// 把一条封禁或白名单变更追加到策略日志；没有日志（未从授权文件启动）时不落盘。
    pub(crate) fn record(&self, line: &str) -> Result<()> {
        let log = self.read().log.clone();
        match log {
            Some(path) => super::policy_log::append(&path, line),
            None => Ok(()),
        }
    }

    /// 检查玩家当前是否允许接入（未封禁、未被踢出，且满足白名单要求）。
    pub(crate) fn check_allowed(&self, player: PlayerId) -> Result<()> {
        let st = self.read();
        if st.banned.contains(&player) {
            bail!("player is banned");
        }
        if st
            .kicked
            .get(&player)
            .is_some_and(|&until| Instant::now() < until)
        {
            bail!("player was kicked");
        }
        if st.whitelist_enabled && !st.whitelist.contains(&player) {
            bail!("player is not whitelisted");
        }
        Ok(())
    }
}
