//! 开服装配收尾：挂载额外维度、重放交接日志、刷新发布缓存并启用重力下落刚体。

use super::{dim_build, refresh_publications, AuthorityState, DimHandle};
use anyhow::Result;
use std::collections::BTreeMap;

pub(super) fn attach_and_recover(
    state: &mut AuthorityState,
    dimensions: &[mw_worldgen::dimension::DimensionDef],
    save_dir: &std::path::Path,
    host: dim_build::Host<'_>,
    applied_upto: u64,
) -> Result<BTreeMap<mw_worldgen::dimension::DimensionId, DimHandle>> {
    let handles = dim_build::attach(state, dimensions, save_dir, host)?;
    // 先重放交接日志，再开放入场。
    let replayed = crate::authority::handoff_replay::recover(state, applied_upto)?;
    if replayed != Default::default() {
        // 重放改了世界与掉落，已构建的发布缓存要跟上，才不会向客户端提供崩溃前的场景。
        refresh_publications(state)?;
        for dim in state.extra_dims() {
            state.in_dim(&dim, refresh_publications)??;
        }
        eprintln!("mw-network: journal replay {replayed:?}");
    }
    state.enable_loose_bodies()?;
    for dim in state.extra_dims() {
        state.in_dim(&dim, AuthorityState::enable_loose_bodies)??;
    }
    Ok(handles)
}
