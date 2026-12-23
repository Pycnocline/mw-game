//! 手持流向扳手右键管线：朝视线方向设箭头，潜行右键取下。
//!
//! 箭头指向的是视线最正对的、不是空气的相邻格，所以沿着管线看过去再点就是顺着看的方向流。
//! 数据和重建在 `Conduits` 里，本模块只把一次点击翻译成 [`VoxelGame::set_arrow`]。

use crate::game::VoxelGame;
use crate::output::FrameOutput;
use crate::survival::Survival;
use glam::Vec3;
#[cfg(feature = "factory")]
use mw_logistics::conduit::ConduitBlocks;
use mw_player::FrameInput;
use mw_world::{BlockPos, AIR};

/// 流向扳手的物品标识，写在 items.json。
pub const ARROW_ITEM: &str = "flow_tool";

const STEPS: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// 视线最正对的、有方块的相邻格。
pub(crate) fn facing_neighbour(game: &VoxelGame, cell: BlockPos, look: Vec3) -> Option<BlockPos> {
    STEPS
        .iter()
        .map(|s| {
            (
                cell.offset(*s),
                Vec3::new(s[0] as f32, s[1] as f32, s[2] as f32),
            )
        })
        .filter(|(n, _)| game.block(*n).is_some_and(|b| b != AIR))
        .map(|(n, d)| (n, d.dot(look)))
        .filter(|&(_, dot)| dot > 0.0)
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(n, _)| n)
}

/// 本帧右键且手持流向扳手，指着一格管线时设或取下箭头，结果写进 `out.notices`。
pub(crate) fn arrow_use(
    game: &mut VoxelGame,
    input: &FrameInput,
    survival: &Survival<'_>,
    out: &mut FrameOutput,
) {
    if out.opened.is_some()
        || out.chest.is_some()
        || out.opened_vault.is_some()
        || out.bench
        || out.placed.is_some()
    {
        return;
    }
    let Some(held) = survival.inv.held() else {
        return;
    };
    if !input.use_pressed || survival.items.get(held.item).key != ARROW_ITEM {
        return;
    }
    let Some(hit) = out.target else { return };
    let cell = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
    let notice = if input.movement.sneak {
        game.clear_arrow(cell)
            .then(|| crate::i18n::tr("play.arrow.cleared"))
    } else {
        let look = game.player().look.direction();
        facing_neighbour(game, cell, look)
            .is_some_and(|n| game.set_arrow(cell, n))
            .then(|| crate::i18n::tr("play.arrow.set"))
    };
    out.notices.extend(notice);
}

#[cfg(feature = "factory")]
const NAMES: [&str; 6] = ["east", "west", "up", "down", "south", "north"];

#[cfg(feature = "factory")]
impl VoxelGame {
    /// 这种方块是不是管线。只看方块表，联机时没有本机工厂线也能判断。
    fn is_conduit_block(&self, block: mw_world::BlockId) -> bool {
        ConduitBlocks::from_registry(&*self.registry)
            .get(block)
            .is_some()
    }

    /// 联机：这一下流向扳手要发的设置文本和提示；点的不是管线时为 `None`。
    pub(crate) fn remote_arrow(&self, cell: BlockPos, sneak: bool) -> Option<(String, String)> {
        let block = self.block(cell)?;
        if !self.is_conduit_block(block) {
            return None;
        }
        if sneak {
            let note = crate::i18n::tr("play.arrow.cleared");
            return Some((mw_factory_host::arrow_item(None), note));
        }
        let next = facing_neighbour(self, cell, self.player().look.direction())?;
        let side = STEPS.iter().position(|&s| cell.offset(s) == next)?;
        let note = crate::i18n::tr("play.arrow.set");
        Some((mw_factory_host::arrow_item(Some(side)), note))
    }

    /// 手持流向扳手瞄着管线时，这一下会把流向设成哪边；不是管线或没有可指的邻格返回 `None`。
    pub fn arrow_preview(&self, hit: Option<mw_player::Hit>) -> Option<String> {
        let c = hit?.cell;
        let cell = BlockPos::new(c.x, c.y, c.z);
        let block = self.block(cell)?;
        if !self.is_conduit_block(block) {
            return None;
        }
        let next = facing_neighbour(self, cell, self.player().look.direction())?;
        let step = STEPS.iter().position(|&s| cell.offset(s) == next)?;
        let side = crate::i18n::tr(&format!("play.face.{}", NAMES[step]));
        Some(crate::i18n::tr_args(
            "play.arrow.preview",
            &[("side", &side)],
        ))
    }
}
