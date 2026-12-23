//! 交接日志的世界域重放：单域走 `World::submit`，同记录多域（如挖方块同时生成掉落）走 `World::submit_group`。

use super::state::AuthorityState;
use anyhow::{anyhow, bail, Result};
use mw_runtime::{GroupCmd, Part as WorldPart, RawCmd};
use mw_worldgen::dimension::DimensionId;

/// 一条日志里待重放的世界域部分。
pub(super) struct WorldRedo {
    pub(super) name: String,
    pub(super) domain: String,
    pub(super) dim: DimensionId,
    pub(super) writer: u64,
    pub(super) writer_op: u64,
    pub(super) payload: Vec<u8>,
    pub(super) post_rev: u64,
}

/// 在各自维度世界里重放一条记录内的全部世界域部分。同维度多部分合为一次 `submit_group`。
pub(super) fn redo_world_parts(st: &mut AuthorityState, parts: Vec<WorldRedo>) -> Result<()> {
    if parts.is_empty() {
        return Ok(());
    }
    if parts.len() == 1 {
        let p = parts.into_iter().next().unwrap();
        let revision = st.in_dim(&p.dim, |st| {
            redo_world(st, &p.domain, p.writer, p.writer_op, &p.payload)
        })??;
        if revision != p.post_rev {
            bail!("domain {} redone to revision {revision}", p.name);
        }
        return Ok(());
    }
    let dim = parts[0].dim.clone();
    let writer = parts[0].writer;
    let writer_op = parts[0].writer_op;
    if parts
        .iter()
        .any(|p| p.dim != dim || p.writer != writer || p.writer_op != writer_op)
    {
        for p in parts {
            let revision = st.in_dim(&p.dim, |st| {
                redo_world(st, &p.domain, p.writer, p.writer_op, &p.payload)
            })??;
            if revision != p.post_rev {
                bail!("domain {} redone to revision {revision}", p.name);
            }
        }
        return Ok(());
    }
    st.in_dim(&dim, |st| redo_group(st, writer, writer_op, &parts))??;
    Ok(())
}

type PreparedPart = (
    Vec<(mw_world::BlockPos, bool)>,
    Vec<mw_world::ChunkPos>,
    Option<usize>,
);

fn prepare_world_part(
    st: &mut AuthorityState,
    domain: &str,
    writer: u64,
    payload: &[u8],
) -> Result<PreparedPart> {
    let (mut cells, mut bulk) = (Vec::new(), Vec::new());
    if domain == super::terrain::TERRAIN_ID {
        bulk = super::terrain::bulk::chunks(payload).map_err(|e| anyhow!("bulk payload: {e}"))?;
        if bulk.is_empty() {
            cells = terrain_cells(payload);
        }
    }
    for pos in cells.iter().map(|(p, _)| p.chunk()).chain(bulk.clone()) {
        st.ensure_resident(pos)?;
    }
    let returned =
        if domain == mw_mod_drops::DROPS_ID && writer == super::factory_step::RETURN_WRITER {
            Some(st.check_return(payload)?)
        } else {
            None
        };
    Ok((cells, bulk, returned))
}

fn finish_world_part(
    st: &mut AuthorityState,
    cells: Vec<(mw_world::BlockPos, bool)>,
    bulk: Vec<mw_world::ChunkPos>,
    returned: Option<usize>,
) {
    if let Some(index) = returned {
        st.finish_return(index);
    }
    for pos in bulk {
        st.mark_chunk_dirty(pos);
    }
    for (pos, placed) in cells {
        st.mark_chunk_dirty(pos.chunk());
        st.track_vacuum_block([pos.x, pos.y, pos.z], placed);
    }
}

/// 在当前换进的维度世界里重做一条世界域提交；地形先补载未驻留的区块。
fn redo_world(
    st: &mut AuthorityState,
    domain: &str,
    writer: u64,
    writer_op: u64,
    payload: &[u8],
) -> Result<u64> {
    let (cells, bulk, returned) = prepare_world_part(st, domain, writer, payload)?;
    let expected_revision = st.world.revision(domain).unwrap_or(0);
    let done = st
        .world
        .submit(RawCmd {
            target: domain.to_owned(),
            player: writer,
            op: writer_op,
            expected_revision,
            payload: payload.to_vec(),
        })
        .map_err(|e| anyhow!("redo submit: {e:?}"))?;
    finish_world_part(st, cells, bulk, returned);
    Ok(done.revision)
}

fn redo_group(
    st: &mut AuthorityState,
    writer: u64,
    writer_op: u64,
    parts: &[WorldRedo],
) -> Result<()> {
    let mut prepared = Vec::with_capacity(parts.len());
    let mut group_parts = Vec::with_capacity(parts.len());
    for p in parts {
        let prep = prepare_world_part(st, &p.domain, writer, &p.payload)?;
        prepared.push(prep);
        let expected_revision = st.world.revision(&p.domain).unwrap_or(0);
        group_parts.push(WorldPart {
            target: p.domain.clone(),
            expected_revision,
            payload: p.payload.clone(),
        });
    }
    let receipts = st
        .world
        .submit_group(GroupCmd {
            player: writer,
            op: writer_op,
            parts: group_parts,
        })
        .map_err(|e| anyhow!("redo submit_group: {e:?}"))?;
    for ((p, receipt), (cells, bulk, returned)) in parts.iter().zip(receipts).zip(prepared) {
        finish_world_part(st, cells, bulk, returned);
        if receipt.revision != p.post_rev {
            bail!("domain {} redone to revision {}", p.name, receipt.revision);
        }
    }
    Ok(())
}

/// 地形载荷里每行 `place x y z 名称` 触及的位置与是否是吸物箱。
fn terrain_cells(payload: &[u8]) -> Vec<(mw_world::BlockPos, bool)> {
    String::from_utf8_lossy(payload)
        .lines()
        .filter_map(|line| {
            let mut it = line.split_whitespace().skip(1);
            let mut c = [0i32; 3];
            for v in &mut c {
                *v = it.next()?.parse().ok()?;
            }
            Some((
                mw_world::BlockPos::new(c[0], c[1], c[2]),
                it.next()? == mw_factory_host::VACUUM_BLOCK,
            ))
        })
        .collect()
}
