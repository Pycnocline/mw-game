//! 手持打标器右键管线：算出要打开选择器的目标和标签号。
//!
//! 只做判断，不改世界。真正打标走 [`VoxelGame::label`]，由选择器提交时调用。

use crate::game::VoxelGame;
use crate::survival::Survival;
use mw_logistics::conduit::ConduitBlocks;
use mw_logistics::tag_look::TagLook;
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
        tag: game.conduits().map_or(1, |c| c.free_tag()),
        existing: false,
    })
}

impl VoxelGame {
    /// 联机：按服务端下发的标签给出选择器请求。指着的不是管线或还没拿到数据时不开。
    pub(crate) fn remote_label_request(
        &self,
        input: &FrameInput,
        survival: Option<&Survival<'_>>,
        target: Option<Hit>,
    ) -> Option<LabelRequest> {
        let s = survival?;
        let held = s.inv.held()?;
        if !input.use_pressed || s.items.get(held.item).key != LABELER_ITEM {
            return None;
        }
        let c = target?.cell;
        let pos = BlockPos::new(c.x, c.y, c.z);
        ConduitBlocks::from_registry(&*self.registry).get(self.block(pos)?)?;
        let labels = &self.remote_life.as_ref()?.marks.labels;
        let found = labels.cells.iter().find(|(p, _)| *p == [c.x, c.y, c.z]);
        let tag = found.map_or(labels.free, |&(_, t)| t);
        (tag != 0).then_some(LabelRequest {
            pos,
            tag,
            existing: found.is_some(),
        })
    }

    /// 标签现有的外观：单机读本机工厂线，联机用服务端下发的。
    pub fn tag_look(&self, tag: u16) -> TagLook {
        if let Some(life) = &self.remote_life {
            let found = life.marks.labels.looks.iter().find(|(t, _)| *t == tag);
            return found.map(|(_, l)| l.clone()).unwrap_or_default();
        }
        let look = self.conduits().and_then(|c| c.looks().get(tag));
        look.cloned().unwrap_or_default()
    }

    /// 联机：把选择器的结果发给服务端打标。单机返回 `false`，由调用方自己打。
    pub fn remote_label(&mut self, pos: BlockPos, tag: u16, look: &TagLook) -> bool {
        self.remote_configure(pos, mw_factory_host::label_item(tag, look))
    }
}
