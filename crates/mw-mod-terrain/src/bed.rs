//! 两格长的床：放床尾时占好床头，拆任意一半整张一起走。哪两格成对见 [`mw_sandbox::bed`]。

use crate::domain::loaded;
use crate::{BlockPos, TerrainRead};
use mw_runtime::Reject;
use mw_sandbox::bed::{half, names};
use mw_world::{coord, BlockId, AIR};

/// 床头那一格被占着或悬空时的拒绝原因。
pub const NO_ROOM: &str = "床头那一格放不下";

/// `block` 放在 `pos` 时，另一半的位置与方块。不是床返回 `None`。
fn partner(
    view: &dyn TerrainRead,
    pos: BlockPos,
    block: BlockId,
) -> Result<Option<(bool, BlockPos, BlockId)>, Reject> {
    let Some(found) = names()
        .find(|n| view.block_id(n) == Some(block))
        .and_then(|n| half(&n))
    else {
        return Ok(None);
    };
    let mut at = pos;
    for (v, d) in at.iter_mut().zip(found.offset) {
        *v = v.checked_add(coord(d)).ok_or(Reject::Invalid("坐标越界"))?;
    }
    let other = view
        .block_id(&found.other)
        .ok_or(Reject::Invalid("床方块未登记"))?;
    Ok(Some((found.head, at, other)))
}

/// 放床时床头要一起写入的格子；床头格须空着且脚下实心。
pub(crate) fn fills(
    view: &dyn TerrainRead,
    pos: BlockPos,
    block: BlockId,
) -> Result<Vec<(BlockPos, BlockId)>, Reject> {
    let Some((head, at, other)) = partner(view, pos, block)? else {
        return Ok(Vec::new());
    };
    if head {
        return Err(Reject::Invalid("床只能从床尾放置"));
    }
    loaded(view, at)?;
    let under = [at[0], at[1].saturating_sub(1), at[2]];
    loaded(view, under)?;
    if !view.vacant(at) || !view.holds(under) {
        return Err(Reject::Invalid(NO_ROOM));
    }
    Ok(vec![(at, other)])
}

/// 拆掉 `pos` 上的 `block` 时要一起清空的另一半。
pub(crate) fn clears(
    view: &dyn TerrainRead,
    pos: BlockPos,
    block: BlockId,
) -> Result<Vec<(BlockPos, BlockId)>, Reject> {
    Ok(partner(view, pos, block)?
        .filter(|&(_, at, other)| view.block(at) == Some(other))
        .map(|(_, at, _)| (at, AIR))
        .into_iter()
        .collect())
}
