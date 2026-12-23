//! 只有房主一个人的授权：本机单人世界用，凭证是宿主每次开服随机生成的票据。
use super::*;
use crate::authority::BlastAccess;
use mw_accounts::{Accounts, AuthError, Request, Session};
use std::time::Duration;

/// 房主的玩家号。固定不变，存档里的背包和位置按它找。
pub const OWNER: PlayerId = PlayerId(1);

/// 只认一张票据、只有一个账号的认证。不能注册或登录。
struct Owner {
    ticket: TicketDigest,
    name: String,
}

impl Accounts for Owner {
    fn authenticate(&self, _: &Request<'_>, _: Duration) -> Result<Session, AuthError> {
        Err(AuthError::Full)
    }
    fn resolve(&self, token_sha256: &TicketDigest) -> Option<u64> {
        (*token_sha256 == self.ticket).then_some(OWNER.0)
    }
    fn is_member(&self, player: u64) -> bool {
        player == OWNER.0
    }
    fn members(&self) -> Vec<u64> {
        vec![OWNER.0]
    }
    fn name_of(&self, player: u64) -> Option<String> {
        self.is_member(player).then(|| self.name.clone())
    }
}

impl AuthorityGrants {
    /// 只让持有 `ticket` 的房主（[`OWNER`]）进服，不受限速，可以用炸药。作弊开关先关着，
    /// 由宿主再用 [`Self::set_host`] 设成世界存的值；开着或在创造模式时能用作弊命令。
    /// `spawn` 是开服时挂载的出生区块，走出去后整个世界可读可改。
    pub fn for_owner(ticket: &[u8; 32], name: &str, spawn: BTreeSet<ChunkPos>) -> Result<Self> {
        let mut grants = Self::new();
        let owner = Owner {
            ticket: hash_ticket(ticket),
            name: name.to_owned(),
        };
        grants.open_to(Arc::new(owner), spawn, [])?;
        grants.set_host(OWNER, false);
        grants.set_blast_access(BlastAccess::Everyone);
        Ok(grants)
    }
}
