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

/// 构造挖掘掉落载荷；空差量返回 `None`。
///
/// 人在里面时东西掉在 `space` 里。站在车外拆的（隔着空间捡不起来），
/// 或者底下没东西接住的，落到外面的 `outside` 那一格。
pub(super) fn build_payload(
    st: &AuthorityState,
    space: u32,
    outside: Option<[i32; 3]>,
    stage: &DropsStage,
) -> Result<Option<Vec<u8>>> {
    if Stage::is_empty(stage) {
        return Ok(None);
    }
    let payload = match outside {
        Some(cell) => {
            let mid = cell.map(|v| v as f32 + 0.5);
            super::exec_throw::payload_in(st, None, Some(mid), stage)?
        }
        None => {
            let loc = DropLocation::in_space(st.cur_dim.as_str(), space);
            super::exec_throw::payload_in(st, Some(&loc), None, stage)?
        }
    };
    Ok(Some(payload))
}

/// 若改方块导致载具消失，把其名下掉落物的 `move_loc` 迁出载荷合并进同一条提交载荷。
pub(super) fn merge_evacuate(
    st: &AuthorityState,
    drops_payload: Option<Vec<u8>>,
    gone: &[SpaceKey],
    pre_poses: &[(SpaceKey, mw_motion::Pose)],
) -> Option<Vec<u8>> {
    let Some(evac) = st.gone_space_drops_payload(gone, pre_poses) else {
        return drops_payload;
    };
    match drops_payload {
        Some(mut base) => {
            base.push(b'\n');
            base.extend_from_slice(&evac);
            Some(base)
        }
        None => Some(evac),
    }
}

/// 改载具一格并让物理跟上。改不了时原样放回并报错。返回因此碎掉、断开或消失的部分。
pub(super) fn change_craft(
    st: &mut AuthorityState,
    key: SpaceKey,
    at: BlockPos,
    block: BlockId,
) -> Result<mw_fleet::Outcome> {
    use anyhow::Context;
    let blocks = st.deck_blocks()?;
    let (yard, spaces) = st.decks.parts().context("fleet missing")?;
    let space = spaces.get_mut(key).context("没有这辆载具")?;
    let old = space.set(at, block).context("超出载具的范围")?;
    let Some(mut out) = yard.fleet.edited(spaces, &yard.catalog, key, at) else {
        if let Some(space) = spaces.get_mut(key) {
            space.set(at, old);
        }
        bail!("载具太大了，或者周围还没加载好");
    };
    // 没了支撑的花草跟着消失。
    let above = at.offset([0, 1, 0]);
    let top = spaces.get(key).map_or(mw_world::AIR, |s| s.get(above));
    let stands = |s: &mw_space_store::Space| {
        top == mw_world::AIR || mw_world::can_stand(s, &*blocks, above, top)
    };
    if let Some(space) = spaces.get_mut(key).filter(|s| !stands(s)) {
        space.set(above, mw_world::AIR);
        if let Some(more) = yard.fleet.edited(spaces, &yard.catalog, key, above) {
            out.lost.extend(more.lost);
            out.split.extend(more.split);
            out.gone.extend(more.gone);
        }
    }
    yard.drivers.retain(|k, _| yard.fleet.core(*k).is_some());
    Ok(out)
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
