//! 载具与大环挖掘掉落的载荷构造、原子日志提交与失败回滚。

use super::handoff_hook::Part;
use super::state::AuthorityState;
use super::terrain::bulk::ChunkEdits;
use anyhow::{bail, Result};
use mw_mod_drops::{DropLocation, DropsStage, DROPS_ID};
use mw_runtime::action::Stage;
use mw_runtime::RawCmd;
use mw_session::{Digest, OpId, PlayerId};
use mw_space_store::SpaceKey;
use mw_world::{BlockId, BlockPos};

type Cause<'a> = ((PlayerId, OpId, Digest), &'a [u8]);

/// 为目标空间构造挖掘掉落载荷；空差量返回 `None`。
pub(super) fn build_payload(
    st: &AuthorityState,
    space: u32,
    stage: &DropsStage,
) -> Result<Option<Vec<u8>>> {
    if Stage::is_empty(stage) {
        return Ok(None);
    }
    let loc = DropLocation::in_space(st.cur_dim.as_str(), space);
    Ok(Some(super::exec_throw::payload_in(st, Some(&loc), stage)?))
}

/// 原子写入日志并提交掉落；掉落提交失败时作废日志、回退修订与原方块，不留下半成品。
#[allow(clippy::too_many_arguments)]
pub(super) fn commit_with_drops(
    st: &mut AuthorityState,
    cause: Cause<'_>,
    mut extra: Vec<Part>,
    drops_payload: Option<Vec<u8>>,
    key: SpaceKey,
    at: BlockPos,
    old_block: Option<BlockId>,
    ring: bool,
) -> Result<()> {
    let ((player, op, _), _) = cause;
    let prev_rev = st.decks.revision();
    if let Some(payload) = &drops_payload {
        extra.push(st.world_part(DROPS_ID, (player.0, op.0), payload));
    }
    let logged = st.commit_decks_logged(Some(cause), &ChunkEdits::new(), extra)?;
    if let Some(payload) = drops_payload {
        let expected_revision = st.world.revision(DROPS_ID).unwrap_or(0);
        if let Err(e) = st.world.submit(RawCmd {
            target: DROPS_ID.into(),
            player: player.0,
            op: op.0,
            expected_revision,
            payload,
        }) {
            let now = st.world.now_ms();
            st.void_logged(logged, player, op, now);
            if let Some(old) = old_block {
                revert_cell(st, key, at, old, ring, prev_rev);
            } else {
                st.rollback_space_edit(key, prev_rev);
            }
            bail!("submit failed: {e:?}");
        }
    }
    Ok(())
}

fn revert_cell(
    st: &mut AuthorityState,
    key: SpaceKey,
    at: BlockPos,
    old: BlockId,
    ring: bool,
    prev_rev: u64,
) {
    if let Ok(blocks) = st.deck_blocks() {
        if ring {
            let _ = st.decks.set_on_ring(key, at, old, &*blocks);
        } else if let Some((yard, spaces)) = st.decks.parts() {
            if let Some(space) = spaces.get_mut(key) {
                space.set(at, old);
                let _ = yard.fleet.edited(spaces, &yard.catalog, key, at);
            }
        }
    }
    st.rollback_space_edit(key, prev_rev);
}

/// 若要提交掉落，先读取目标格原方块以便掉落提交失败时精确恢复。
pub(super) fn read_old_block(
    st: &AuthorityState,
    key: SpaceKey,
    at: BlockPos,
    ring: bool,
) -> Option<BlockId> {
    let space = if ring {
        st.decks.ring(key)?.1
    } else {
        st.decks.craft(key)?.1
    };
    Some(space.get(at))
}
