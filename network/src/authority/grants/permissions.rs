//! 管理命令的逐项许可。管理员权限同时登记到共享策略，由策略作最终判定。
use super::*;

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
    /// `/dim` 切换自己所在的维度。
    Dim,
    /// `/webpair` 为自己生成网页控制台配对码。
    Web,
    /// 管理员命令（`/kick`、`/ban`、`/unban`、`/whitelist`、`/explosives`）。
    Admin,
    /// `/forceload` 强制加载区块；单列出来，开了作弊的房主不必当管理员也能用。
    Forceload,
    /// `/waypoint` 个人路标，只改发令玩家自己的路标，所有玩家默认可用。
    Waypoint,
    /// `/claim`、`/unclaim` 与 `/team` 领地与队伍命令，所有玩家默认可用（仍受授权文件区块权限约束）。
    Claim,
    /// `//` 与 `/edit` 体素区域雕刻命令。
    Sculpt,
    /// 创造指令（换模式、飞行、改速度、清背包、回血等）。
    Creative,
    /// 回家、回出生点、看种子这类人人可用的指令，所有玩家默认可用。
    Player,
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
            "dim" => Some(Self::Dim),
            "web" => Some(Self::Web),
            "admin" => Some(Self::Admin),
            "forceload" => Some(Self::Forceload),
            "waypoint" => Some(Self::Waypoint),
            "claim" => Some(Self::Claim),
            "sculpt" => Some(Self::Sculpt),
            "creative" => Some(Self::Creative),
            "player" => Some(Self::Player),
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
            Self::Dim => "dim",
            Self::Web => "web",
            Self::Admin => "admin",
            Self::Forceload => "forceload",
            Self::Waypoint => "waypoint",
            Self::Claim => "claim",
            Self::Sculpt => "sculpt",
            Self::Creative => "creative",
            Self::Player => "player",
        }
    }
}

impl CommandPerm {
    /// 世界开了作弊（或房主在创造模式）时房主能拿到的权限。
    pub(crate) fn host_grantable(self) -> bool {
        !matches!(self, Self::Admin | Self::Web)
    }
}

impl AuthorityGrants {
    /// 认定本进程的房主，`cheats` 是世界的作弊开关。只能由开服的一方在进程内调用，
    /// 任何网络请求都到不了这里。
    pub fn set_host(&self, player: PlayerId, cheats: bool) {
        self.policy.set_host(player, cheats);
    }

    /// 房主与当前作弊开关，供开服的一方存盘；没认房主时为空。
    pub fn host(&self) -> Option<(PlayerId, bool)> {
        self.policy.host()
    }

    /// 这名玩家是不是房主。
    pub fn is_host(&self, player: PlayerId) -> bool {
        self.host().is_some_and(|(p, _)| p == player)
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
        if perm == CommandPerm::Forceload && self.policy.is_admin(player) {
            return true;
        }
        // 开服时用 `--admin` 指名的账号拥有全部命令。
        if matches!(
            perm,
            CommandPerm::Waypoint | CommandPerm::Claim | CommandPerm::Player
        ) || (perm.host_grantable() && self.host() == Some((player, true)))
            || (self.member(player) && self.policy.is_admin(player))
        {
            return true;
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
}
