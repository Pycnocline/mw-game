//! 独立服务端体素雕刻（`mw-sculpt`）宿主页：按 `(维度, 玩家)` 维护会话并经 `terrain::bulk` 事务提交。
//!
//! 本模块与单机共用 `mw_sculpt` 规则库，保留状态方块保护与逐区块写权限校验，不依赖任何图形或桌面库。

mod dispatch;
mod op;
mod parse;
mod world;

use self::dispatch::dispatch;
use self::op::SculptOp;
use self::parse::parse_op;
use self::world::{ServerBlockReg, ServerSculptWorld};
use crate::authority::block_table;
use crate::authority::handoff::Ledger;
use crate::authority::srv_cmd::{ServerCommandOutcome, ServerCommandReceipt};
use crate::authority::state::{qualify, AuthorityState};
use crate::authority::terrain::bulk::{encode, group, HOST_WRITER};
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{bail, Context, Result};
use mw_runtime::RawCmd;
use mw_sculpt::SculptSession;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{BlockPos, ChunkPos};
use std::collections::{BTreeMap, BTreeSet};

const MAX_RECEIPT_MSG: usize = 512;

/// 服务端内存中的雕刻会话表（地形变更本身已写入权威地形与交接日志）。
#[derive(Default)]
pub(in crate::authority) struct SculptHost {
    sessions: BTreeMap<(String, u64), SculptSession>,
}

/// 执行一条已通过 `CommandPerm::Sculpt` 鉴权的服务端雕刻命令。
pub(in crate::authority) fn execute_sculpt(
    st: &mut AuthorityState,
    player: PlayerId,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    args: &[String],
) -> Result<ServerCommandReceipt> {
    let op = parse_op(args)?;
    let key = (qualify("sculpt", &st.cur_dim), player.0);
    let mut session = st.sculpt.sessions.get(&key).cloned().unwrap_or_default();

    // 涉及读写世界的命令先确保选区内的已授权区块驻留（区域模式）。
    if let Some(chunks) = preflight_chunks(&session, &op) {
        let write = !matches!(op, SculptOp::Copy | SculptOp::Distr);
        for chunk in chunks {
            let ok = if write {
                st.grants.can_edit(ticket, chunk).is_some()
            } else {
                st.grants.authorize(ticket, chunk).is_some()
            };
            if ok {
                let _ = st.ensure_resident(chunk);
            }
        }
    }

    let reference = block_table::reference()?;
    let (_, terrain) = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("terrain missing")?;
    let mut sw = ServerSculptWorld::new(st, terrain, reference, *ticket);
    let reg = ServerBlockReg::new(&st.block_table, &st.block_names, reference);
    let message = dispatch(st, player, &mut session, &mut sw, &reg, op)?;
    let message = truncate_utf8(&message, MAX_RECEIPT_MSG);
    let writes: Vec<([i32; 3], mw_world::BlockId)> = sw
        .writes
        .into_iter()
        .map(|(p, id)| ([p.x, p.y, p.z], id))
        .collect();

    if writes.is_empty() {
        st.sculpt.sessions.insert(key, session);
        let revision = st.world.revision(TERRAIN_ID).unwrap_or(0);
        return Ok(ServerCommandReceipt {
            outcome: ServerCommandOutcome::Applied,
            revision,
            chunk: None,
            message,
        });
    }

    let edits = group(&writes);
    for &chunk in edits.keys() {
        if st.grants.can_edit(ticket, chunk).is_none() {
            bail!(
                "chunk access denied: ({}, {}, {})",
                chunk.x,
                chunk.y,
                chunk.z
            );
        }
    }
    let expected_revision = st.world.revision(TERRAIN_ID).context("terrain missing")?;
    let writer_op = expected_revision
        .checked_add(1)
        .context("terrain revision exhausted")?;
    let first_chunk = edits.keys().next().copied();
    let payload = encode(&edits);
    let planned = ServerCommandReceipt {
        outcome: ServerCommandOutcome::Applied,
        revision: writer_op,
        chunk: first_chunk,
        message: message.clone(),
    };
    let part = st.world_part(TERRAIN_ID, (HOST_WRITER, writer_op), &payload);
    let logged = st.log_parts(
        Ledger::Server,
        (who.0, who.1, st.world.now_ms(), who.3),
        mw_journal::Handoff::None,
        vec![part],
        &planned.encode()?,
    )?;
    if let Err(err) = st.world.submit(RawCmd {
        target: TERRAIN_ID.into(),
        player: HOST_WRITER,
        op: writer_op,
        expected_revision,
        payload,
    }) {
        st.void_logged(logged, who.0, who.1, who.2);
        bail!("sculpt commit failed: {err:?}");
    }
    let dirty: Vec<ChunkPos> = edits.keys().copied().collect();
    for chunk in dirty {
        st.mark_chunk_dirty(chunk);
    }
    st.sculpt.sessions.insert(key, session);
    Ok(planned)
}

fn preflight_chunks(session: &SculptSession, op: &SculptOp) -> Option<BTreeSet<ChunkPos>> {
    match op {
        SculptOp::Set { .. }
        | SculptOp::Replace { .. }
        | SculptOp::Walls { .. }
        | SculptOp::Faces { .. }
        | SculptOp::Hollow { .. }
        | SculptOp::Overlay { .. }
        | SculptOp::Copy
        | SculptOp::Cut
        | SculptOp::Distr
        | SculptOp::Smooth { .. }
        | SculptOp::Naturalize => {
            let r = session.region()?;
            if r.volume() > mw_sculpt::MAX_EDIT_CELLS as u64 {
                return None;
            }
            Some(chunks_between(r.min.chunk(), r.max.chunk()))
        }
        SculptOp::BrushAt {
            center: [x, y, z],
            brush,
        } => {
            let r = brush.reach() as i32;
            let a = BlockPos::new(x - r, y - r, z - r).chunk();
            let b = BlockPos::new(x + r, y + r, z + r).chunk();
            Some(chunks_between(a, b))
        }
        _ => None,
    }
}

fn chunks_between(a: ChunkPos, b: ChunkPos) -> BTreeSet<ChunkPos> {
    let mut set = BTreeSet::new();
    for z in a.z..=b.z {
        for y in a.y..=b.y {
            for x in a.x..=b.x {
                set.insert(ChunkPos::new(x, y, z));
            }
        }
    }
    set
}

fn truncate_utf8(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_owned();
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_owned()
}
