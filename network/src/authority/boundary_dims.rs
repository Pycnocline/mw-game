//! 额外维度的存档写入，供安全边界与主维度同一批次提交。

use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, Context, Result};
use mw_save::{ChunkStore, DirStore};
use mw_world::BlockRegistry;

/// 额外维度的脏区块、容器与系统域写进各自的维度命名空间，与主维度同一批次提交。
/// 返回各维度待登记的容器修订；提交成功之后才清脏集并登记。
pub(super) fn save_extra_dims(
    st: &mut AuthorityState,
    store: &mut DirStore,
    blocks: &dyn BlockRegistry,
) -> Result<Vec<(mw_worldgen::dimension::DimensionId, Option<u64>)>> {
    let mut revs = Vec::new();
    for dim in st.extra_dims() {
        let rev = st.in_dim(&dim, |st| {
            let slug = dim.file_slug();
            let snap = st
                .world
                .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
                .context("missing terrain snapshot")?
                .1;
            store.in_dimension(&slug, |s| {
                for &pos in &st.dirty_chunks {
                    if let Some(chunk) = snap.chunks.get(&pos) {
                        s.put(pos, chunk);
                    }
                }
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
                Ok::<_, anyhow::Error>(rev)
            })
        })??;
        revs.push((dim, rev));
    }
    Ok(revs)
}
