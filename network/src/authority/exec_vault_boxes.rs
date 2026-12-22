//! 终端存取经外接口落到箱子里的部分：拆成盘里做的操作和一份箱子差量。
//!
//! 两部分和背包写进同一条交接日志，重放各做各的。

use super::state::AuthorityState;
use anyhow::{anyhow, Result};
use mw_mod_containers::{supply_put, supply_take, ContainersStage};
use mw_vault_host::VaultOp;
use std::collections::BTreeMap;

/// 盘里做的操作（全落在箱子时没有）和箱子差量（不碰箱子时没有）。
pub(super) fn split(
    st: &mut AuthorityState,
    pos: [i32; 3],
    action: &VaultOp,
) -> Result<(Option<VaultOp>, Option<ContainersStage>)> {
    let whole = (Some(action.clone()), None);
    let (item, qty, taking) = match action {
        VaultOp::Take { item, qty } => (item, *qty, true),
        VaultOp::Put { item, qty, .. } => (item, *qty, false),
        _ => return Ok(whole),
    };
    let host = st
        .factory
        .as_mut()
        .ok_or_else(|| anyhow!("no factory line"))?;
    let (boxes, _) = host.vault_external(pos, &mut st.chests.containers);
    let Some(share) = host.vault_disk_share(pos, item, qty, taking) else {
        return Ok(whole);
    };
    if boxes.is_empty() || share >= qty {
        return Ok(whole);
    }
    let rest = qty - share;
    let chests = &st.chests.containers;
    let stage = if taking {
        supply_take(chests, &boxes, &BTreeMap::from([(item.clone(), rest)]))
    } else {
        supply_put(chests, &boxes, item, rest)
    }
    .ok_or_else(|| anyhow!("外接的箱子里不够，或放不下"))?;
    let mut disks = action.clone();
    if let VaultOp::Take { qty, .. } | VaultOp::Put { qty, .. } = &mut disks {
        *qty = share;
    }
    Ok(((share > 0).then_some(disks), Some(stage)))
}
