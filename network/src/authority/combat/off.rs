//! 未启用 `combat` 特性时的空接线：服务端只保留底座，战斗包按普通休眠包处理。

use crate::authority::state::AuthorityState;
use anyhow::Result;
use mw_items::ItemRegistry;
use mw_runtime::{ActorSpec, PackPlan, StateStore};

pub(in crate::authority) struct CombatServer(std::convert::Infallible);

impl CombatServer {
    pub(in crate::authority) fn save(&self, _: &mut dyn StateStore) -> Result<()> {
        match self.0 {}
    }
}

pub(in crate::authority) fn kinds(_: &PackPlan) -> Vec<(&'static str, ActorSpec)> {
    Vec::new()
}

pub(in crate::authority) fn append_items(_: &PackPlan, _: &mut mw_items::Catalog) -> Result<bool> {
    Ok(false)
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

impl AuthorityState {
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
