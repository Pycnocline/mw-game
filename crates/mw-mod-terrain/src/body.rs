//! 占好几格的整机：放下时占齐全部格子，拆任意一格就整台拆走。格子的编码见 [`mw_world::body`]。

use crate::domain::loaded;
use crate::{BlockPos, TerrainRead};
use mw_runtime::Reject;
use mw_world::{body::fill_name, BlockId, Body, AIR};

/// 放整机时有格子被占着的拒绝原因，界面据此提示。
pub const NO_ROOM: &str = "放不下整台机器";

fn moved(p: BlockPos, by: [i32; 3], sign: i32) -> Result<BlockPos, Reject> {
    let mut out = p;
    for (v, d) in out.iter_mut().zip(by) {
        *v = v.checked_add(d * sign).ok_or(Reject::Invalid("坐标越界"))?;
    }
    Ok(out)
}

/// `pos` 所属整机的主格；单格方块和孤立的占位格就是它自己。
/// 挖掘规格、箱内物和容器锁都记在主格上。
pub fn home(view: &dyn TerrainRead, pos: BlockPos) -> BlockPos {
    let Some(Body::Fill(off)) = view.block(pos).and_then(|b| view.body(b)) else {
        return pos;
    };
    let Ok(home) = moved(pos, off, -1) else {
        return pos;
    };
    match view.block(home).and_then(|b| view.body(b)) {
        Some(Body::Home(cells)) if cells.contains(&off) => home,
        _ => pos,
    }
}

/// 整机其余各格要写入的占位方块；有一格被占就整台不放。
pub(crate) fn fills(
    view: &dyn TerrainRead,
    pos: BlockPos,
    block: BlockId,
) -> Result<Vec<(BlockPos, BlockId)>, Reject> {
    let cells = match view.body(block) {
        Some(Body::Home(cells)) => cells,
        Some(Body::Fill(_)) => return Err(Reject::Invalid("放置的方块无效")),
        None => return Ok(Vec::new()),
    };
    let fill = |off: &[i32; 3]| {
        let at = moved(pos, *off, 1)?;
        loaded(view, at)?;
        if !view.vacant(at) {
            return Err(Reject::Invalid(NO_ROOM));
        }
        let id = view.block_id(&fill_name(*off));
        Ok((at, id.ok_or(Reject::Invalid("占位方块未登记"))?))
    };
    cells.iter().map(fill).collect()
}

/// 拆掉主格 `home` 上的 `block` 时要一起清空的占位格。
pub(crate) fn clears(
    view: &dyn TerrainRead,
    home: BlockPos,
    block: BlockId,
) -> Result<Vec<(BlockPos, BlockId)>, Reject> {
    let Some(Body::Home(cells)) = view.body(block) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for off in cells.iter() {
        let at = moved(home, *off, 1)?;
        let ours = |b| view.body(b) == Some(Body::Fill(*off));
        if view.block(at).is_some_and(ours) {
            out.push((at, AIR));
        }
    }
    Ok(out)
}
