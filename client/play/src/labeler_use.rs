//! 手持打标器右键管线：算出要打开选择器的目标和标签号。
//!
//! 只做判断，不改世界。真正打标走 [`VoxelGame::label`]，由选择器提交时调用。

use crate::game::VoxelGame;
use crate::survival::Survival;
use mw_player::{FrameInput, Hit};
use mw_world::BlockPos;

/// 打标器物品的标识，写在 items.json。
pub const LABELER_ITEM: &str = "labeler";

/// 选择器要打开的目标。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LabelRequest {
    pub pos: BlockPos,
    /// 目标已有的标签；没有标签时给一个没被占用的新号。
    pub tag: u16,
    /// 目标原本是否已有标签。
    pub existing: bool,
}

/// 本帧右键且手持打标器，指着一根管线时给出请求。
pub(crate) fn label_request(
    game: &VoxelGame,
    input: &FrameInput,
    survival: &Survival<'_>,
    target: Option<Hit>,
) -> Option<LabelRequest> {
    let held = survival.inv.held()?;
    if !input.use_pressed || survival.items.get(held.item).key != LABELER_ITEM {
        return None;
    }
    let c = target?.cell;
    let pos = BlockPos::new(c.x, c.y, c.z);
    let tag = game.pick_tag(pos)?;
    if tag != 0 {
        return Some(LabelRequest {
            pos,
            tag,
            existing: true,
        });
    }
    Some(LabelRequest {
        pos,
        tag: free_tag(game),
        existing: false,
    })
}

/// 最小的、既没标过格子也没登记外观的标签号。
fn free_tag(game: &VoxelGame) -> u16 {
    let Some(conduits) = game.conduits() else {
        return 1;
    };
    let used = |t: u16| {
        conduits.looks().get(t).is_some() || conduits.tags().entries().any(|(_, x)| x == t)
    };
    (1..=u16::MAX).find(|&t| !used(t)).unwrap_or(u16::MAX)
}
