//! 账号开放授权：授权表之外，账号库里的每个账号都按同一套出生区块与区域规则进服。
//! 认证本身在 `mw-accounts`，这里只把账号换算成区块权限。
use super::region::Rule;
use super::*;
use mw_accounts::Accounts;

#[derive(Clone)]
pub(super) struct Open {
    pub(super) directory: Arc<dyn Accounts>,
    pub(super) spawn: BTreeSet<ChunkPos>,
    pub(super) rules: Vec<Rule>,
    admins: BTreeSet<String>,
}

impl std::fmt::Debug for Open {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Open")
            .field("spawn", &self.spawn)
            .field("admins", &self.admins)
            .finish_non_exhaustive()
    }
}

impl AuthorityGrants {
    /// 让账号库里的账号进服：`spawn` 是开服时挂载的出生区块，走出去后整个世界可读可改。
    /// `admins` 里的账号名有管理员权限与全部命令。
    pub fn open_to(
        &mut self,
        directory: Arc<dyn Accounts>,
        spawn: BTreeSet<ChunkPos>,
        admins: impl IntoIterator<Item = String>,
    ) -> Result<()> {
        ensure!(!spawn.is_empty(), "accounts need a spawn chunk");
        let admins = admins.into_iter().map(|n| n.to_lowercase()).collect();
        self.open = Some(Arc::new(Open {
            directory,
            spawn,
            rules: vec![Rule::everywhere()],
            admins,
        }));
        for player in self.open.iter().flat_map(|o| o.directory.members()) {
            self.welcome(PlayerId(player));
        }
        Ok(())
    }

    /// 认证接口；没开账号登录时为空。
    pub(in crate::authority) fn directory(&self) -> Option<Arc<dyn Accounts>> {
        self.open.as_ref().map(|o| Arc::clone(&o.directory))
    }

    /// 账号第一次出现时登记展示名与管理员身份（两者都在共享策略里）。
    pub(in crate::authority) fn welcome(&self, player: PlayerId) {
        let Some(open) = &self.open else { return };
        let Some(name) = open.directory.name_of(player.0) else {
            return;
        };
        // 账号名的字符集比展示名窄，登记失败只会退回显示玩家号。
        let _ = self.set_display_name(player, &name);
        if open.admins.contains(&name.to_lowercase()) {
            self.set_admin(player, true);
        }
    }

    pub(super) fn member(&self, player: PlayerId) -> bool {
        (self.open.as_ref()).is_some_and(|o| o.directory.is_member(player.0))
    }

    /// 精确授权的区块：授权表里逐条登记的，或账号的出生区块。
    pub(super) fn exact(&self, player: PlayerId, pos: ChunkPos) -> bool {
        self.visible.contains(&(player, pos))
            || (self.open.as_ref()).is_some_and(|o| o.spawn.contains(&pos) && self.member(player))
    }

    /// 适用于这个玩家的区域规则：授权表里的优先，账号用开放规则。
    pub(super) fn rules_of(&self, player: PlayerId) -> Option<&[Rule]> {
        self.regions.of(player).or_else(|| {
            let open = self.open.as_ref()?;
            self.member(player).then_some(&open.rules[..])
        })
    }
}
