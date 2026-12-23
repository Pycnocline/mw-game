//! 手持桶右键：空桶舀起水或熔岩的源方块，满桶把源方块放在面前。
//!
//! 只做水和熔岩这两种世界里的流体（有源方块的）；气体桶和油桶装的是机器里的流体，不放进世界。
//! 放下的源方块交给流体模拟继续流动，舀走源之后流动的部分按模拟规则退去。

pub(crate) mod campfire;
mod casting;
pub(crate) mod fishing;

use crate::game::VoxelGame;
use crate::output::FrameOutput;
use crate::survival::{Mode, Survival};
use mw_items::{ItemId, ItemStack};
use mw_player::FrameInput;
use mw_world::fluid::replaceable;
use mw_world::{BlockPos, BlockRegistry, FluidInfo};

/// 流体格对应的满桶物品；不是水或熔岩（或这份物品表里没有满桶）返回 `None`。
pub(crate) fn bucket_for(
    game: &VoxelGame,
    items: &mw_items::ItemRegistry,
    pos: BlockPos,
) -> Option<ItemId> {
    let id = game.block(pos)?;
    let def = game.registry().def(id)?;
    let key = FILLED_BUCKETS.iter().find(|(_, b)| *b == def.name)?.0;
    items.id(key)
}

/// 空桶的物品标识，写在 items.json。
pub const EMPTY_BUCKET: &str = "bucket";

/// 满桶物品标识与它装的流体源方块名。
pub const FILLED_BUCKETS: [(&str, &str); 2] =
    [("bucket_water", "base:water"), ("bucket_lava", "base:lava")];

/// 取桶够得着的距离，格。
const REACH: f32 = 5.0;
/// 沿视线找流体的步长，格。
const STEP: f32 = 0.05;

/// 视线上第一个流体格或实心格。返回（格，是流体源）；先碰到实心格或没碰到返回 `None`。
pub(crate) fn first_fluid(
    game: &VoxelGame,
    eye: [f64; 3],
    dir: [f32; 3],
) -> Option<(BlockPos, bool)> {
    first_fluid_within(game, eye, dir, REACH)
}

/// 同 [`first_fluid`]，只找 `reach` 格以内的。
pub(crate) fn first_fluid_within(
    game: &VoxelGame,
    eye: [f64; 3],
    dir: [f32; 3],
    reach: f32,
) -> Option<(BlockPos, bool)> {
    let reg = game.registry();
    let mut last = None;
    let mut t = 0.0;
    while t <= reach {
        let p = BlockPos::new(
            (eye[0] + f64::from(dir[0] * t)).floor() as i32,
            (eye[1] + f64::from(dir[1] * t)).floor() as i32,
            (eye[2] + f64::from(dir[2] * t)).floor() as i32,
        );
        if last != Some(p) {
            last = Some(p);
            let id = game.block(p)?;
            // 水草挡住桶：舀水会把它一起舀没。
            if reg.submerged_in(id).is_some() {
                return None;
            }
            if let Some(info) = reg.fluid(id) {
                return Some((p, info.is_source()));
            }
            if reg.is_solid(id) {
                return None;
            }
        }
        t += STEP;
    }
    None
}

/// 用掉一个桶换成 `result`：生存模式桶数减一、结果进背包放不下就丢在脚边；创造模式不改背包。
fn swap_bucket(game: &mut VoxelGame, s: &mut Survival<'_>, result: ItemId) {
    if s.mode == Mode::Creative {
        return;
    }
    let slot = s.inv.selected;
    let Some(held) = s.inv.inv.get(slot) else {
        return;
    };
    let new = ItemStack::new(result, 1);
    if held.count <= 1 {
        s.inv.inv.set(slot, Some(new));
    } else {
        s.inv.inv.set(
            slot,
            Some(ItemStack {
                count: held.count - 1,
                ..held
            }),
        );
        if let Some(left) = s.inv.give(s.items, new) {
            let at = game.player().body.pos;
            game.drop_item(
                (at + glam::DVec3::Y * 0.5).as_vec3().to_array(),
                left,
                s.items.max_stack(left.item),
                0.5,
            );
        }
    }
}

/// 本帧右键且手持桶时舀起或放下流体，结果写进 `out.notices`。
pub(crate) fn bucket_use(
    game: &mut VoxelGame,
    input: &FrameInput,
    survival: &mut Survival<'_>,
    out: &mut FrameOutput,
) {
    // 钓鱼和桶一样是对着水用的手持物品，并且不按键也要推进咬钩计时。
    fishing::fishing(game, input, survival, out);
    campfire::campfire(game, input, survival, out);
    casting::casting(game, input, out);
    crate::voyage::travel::voyage(game, input, survival, out);
    crate::village::village_use(game, input, survival, out);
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
    if !input.use_pressed {
        return;
    }
    let key = survival.items.get(held.item).key.clone();
    let eye = out.camera.eye.to_array();
    let dir = game.player().look.direction().to_array();
    if key == EMPTY_BUCKET {
        let Some((pos, true)) = first_fluid(game, eye, dir) else {
            return;
        };
        let Some(id) = game.block(pos) else { return };
        let name = game.registry().def(id).map(|d| d.name.clone());
        let filled = FILLED_BUCKETS
            .iter()
            .find(|(_, b)| Some(*b) == name.as_deref())
            .and_then(|(i, _)| survival.items.id(i));
        let Some(filled) = filled else { return };
        if game
            .commit_terrain_blocks(&[(pos, mw_world::AIR)])
            .is_empty()
        {
            return;
        }
        swap_bucket(game, survival, filled);
        return;
    }
    let Some((_, block)) = FILLED_BUCKETS.iter().find(|(i, _)| *i == key) else {
        return;
    };
    let (Some(hit), Some(source), Some(empty)) = (
        out.target,
        game.registry().lookup(block),
        survival.items.id(EMPTY_BUCKET),
    ) else {
        return;
    };
    let at = hit.adjacent();
    let pos = BlockPos::new(at.x, at.y, at.z);
    let free = game
        .block(pos)
        .is_some_and(|b| replaceable(game.registry(), b) || fluid_not_source(game.registry(), b));
    if !free {
        return;
    }
    if game.commit_terrain_blocks(&[(pos, source)]).is_empty() {
        return;
    }
    swap_bucket(game, survival, empty);
}

/// 流动的流体格（非源）也能被新放下的源替换。
fn fluid_not_source(reg: &dyn BlockRegistry, id: mw_world::BlockId) -> bool {
    reg.fluid(id).is_some_and(|i: FluidInfo| !i.is_source())
}
