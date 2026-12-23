//! 未启用 `combat` 特性时的空接线：服务端只保留底座，战斗包按普通休眠包处理。

use crate::authority::state::AuthorityState;
use anyhow::Result;
use mw_items::ItemRegistry;
use mw_runtime::{PackPlan, StateStore};

pub(in crate::authority) struct CombatServer(std::convert::Infallible);

impl CombatServer {
    pub(in crate::authority) fn save(&self, _: &mut dyn StateStore) -> Result<()> {
        match self.0 {}
    }

    pub(in crate::authority) fn player_revived(&mut self, _: u64, _: mw_session::PlayerId) {
        match self.0 {}
    }
}

pub(in crate::authority) mod attack {
    use crate::authority::command::{AuthorityCommand, CommandReceipt};
    use crate::authority::state::AuthorityState;
    use mw_session::{Digest, OpId, PlayerId};

    pub(in crate::authority) fn run(
        _: &mut AuthorityState,
        _: &[u8; 32],
        _: (PlayerId, OpId, u64, Digest),
        _: &AuthorityCommand,
    ) -> anyhow::Result<CommandReceipt> {
        anyhow::bail!("combat not wired")
    }
}

pub(in crate::authority) mod hound {
    use crate::authority::command::{AuthorityCommand, CommandReceipt};
    use crate::authority::state::AuthorityState;
    use mw_session::{Digest, OpId, PlayerId};

    pub(in crate::authority) fn feed(
        _: &mut AuthorityState,
        _: &[u8; 32],
        _: (PlayerId, OpId, u64, Digest),
        _: &AuthorityCommand,
    ) -> anyhow::Result<CommandReceipt> {
        anyhow::bail!("combat not wired")
    }
}

/// 与启用战斗时同形的命中记录；没有战斗就永远取不到。
#[derive(Clone, Copy)]
pub(in crate::authority) struct MobHit {
    pub at_ms: u64,
    pub mob: u64,
    pub player: mw_session::PlayerId,
    pub damage: u32,
}

impl AuthorityState {
    pub(in crate::authority) fn take_mob_hits(&mut self) -> Vec<MobHit> {
        Vec::new()
    }

    pub(in crate::authority) fn blast_mobs(
        &mut self,
        _: &[(u64, u32, [i32; 3], u16)],
    ) -> Result<()> {
        Ok(())
    }

    pub(in crate::authority) fn step_combat(&mut self) -> Result<()> {
        Ok(())
    }
}

pub(in crate::authority) fn open(
    _: &PackPlan,
    _: &mut dyn StateStore,
    _: (i64, u64),
    _: &crate::authority::wildlife::Wildlife,
    _: (&ItemRegistry, &[String]),
) -> Result<Option<CombatServer>> {
    Ok(None)
}
