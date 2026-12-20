//! 未启用 `farm` 特性时的空接线：服务端只保留底座，农耕包按普通休眠包处理。

use crate::authority::block_table::BlockTable;
use crate::authority::command::AuthorityCommand;
use crate::authority::exec_act::Planned;
use crate::authority::state::AuthorityState;
use anyhow::Result;
use mw_actions::base::BaseViews;
use mw_runtime::{PackPlan, StateStore};
use mw_session::PlayerId;

pub(in crate::authority) struct FarmServer(std::convert::Infallible);

impl FarmServer {
    pub(in crate::authority) fn save(&self, _: &mut dyn StateStore) -> Result<()> {
        match self.0 {}
    }
}

pub(in crate::authority) fn items(
    _: &PackPlan,
    given: Option<std::sync::Arc<mw_items::ItemRegistry>>,
) -> Result<std::sync::Arc<mw_items::ItemRegistry>> {
    match given {
        Some(items) => Ok(items),
        None => {
            let (items, _) =
                mw_sandbox::builtin().map_err(|e| anyhow::anyhow!("builtin items {e:?}"))?;
            Ok(std::sync::Arc::new(items))
        }
    }
}

pub(in crate::authority) fn prepare_blocks(_: &PackPlan, _: &mut mw_world::Registry) -> Result<()> {
    Ok(())
}

pub(in crate::authority) fn open(
    _: &PackPlan,
    _: &mut dyn StateStore,
    items: &mw_items::ItemRegistry,
    block_names: &[String],
    _: i64,
    _: u64,
) -> Result<(Option<FarmServer>, std::sync::Arc<BlockTable>)> {
    Ok((
        None,
        std::sync::Arc::new(BlockTable::build(block_names, items)?),
    ))
}

pub(in crate::authority) mod plan {
    use super::*;

    pub(in crate::authority) struct Broken;

    pub(in crate::authority) fn begin(_: &mut AuthorityState) {}

    pub(in crate::authority) fn peek_break(
        _: &AuthorityState,
        _: &AuthorityCommand,
    ) -> Option<Broken> {
        None
    }

    pub(in crate::authority) fn plan_use(
        _: &mut AuthorityState,
        _: &BaseViews<'_>,
        _: PlayerId,
        _: [i32; 3],
        _: u64,
        _: u64,
    ) -> Result<Option<Planned>> {
        Ok(None)
    }

    pub(in crate::authority) fn settle(_: &mut AuthorityState, _: Option<Broken>, _: u64) {}
}

impl AuthorityState {
    pub(in crate::authority) fn step_farm(&mut self) -> Result<()> {
        Ok(())
    }
}
