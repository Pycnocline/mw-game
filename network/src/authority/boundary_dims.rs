//! 额外维度的存档写入，供安全边界与主维度同一批次提交。

use super::boundary::{copy_dirty, Copies};
use super::state::AuthorityState;
use anyhow::{anyhow, Result};
use mw_save::DirStore;
use mw_world::BlockRegistry;
use mw_worldgen::dimension::DimensionId;
use std::sync::Arc;

/// 一个额外维度已编码进批次后，提交成功时要登记的内容。
pub(super) struct DimStage {
    pub(super) dim: DimensionId,
    pub(super) chunks: Arc<Copies>,
    pub(super) chests: Option<u64>,
}

/// 额外维度的容器与系统域写进各自的维度命名空间，与主维度同一批次提交；脏区块只拷贝。
pub(super) fn stage_extra_dims(
    st: &mut AuthorityState,
    store: &mut DirStore,
    blocks: &dyn BlockRegistry,
) -> Result<Vec<DimStage>> {
    let mut out = Vec::new();
    for dim in st.extra_dims() {
        let slug = dim.file_slug();
        let (chunks, chests) = st.in_dim(&dim, |st| {
            let chunks = copy_dirty(&st.world, &st.dirty_chunks)?;
            store.in_dimension(&slug, |s| {
                st.wildlife.save(s)?;
                st.load_tickets.save(s)?;
                st.circuit.save(s)?;
                st.decks.save(s, blocks)?;
                if let Some(f) = st.factory.as_mut() {
                    f.save(s)?;
                }
                st.chests.catch_up_all(st.world.now_ms());
                let rev = st.chests.stage_save(s)?;
                st.world
                    .save_at_boundary(s)
                    .map_err(|e| anyhow!("save_at_boundary {e:?}"))?;
                Ok::<_, anyhow::Error>((chunks, rev))
            })
        })??;
        out.push(DimStage {
            dim,
            chunks: Arc::new(chunks),
            chests,
        });
    }
    Ok(out)
}
