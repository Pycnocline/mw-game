//! 两格长的床的单机直写路径：放下、拆掉另一半、按世界事件收拾落单的半张。
//! 哪两格成对只由 [`mw_sandbox::bed`] 回答；走动作的路径在地形域里。

use crate::game::VoxelGame;
use mw_sandbox::bed::{half, Half};
use mw_world::support::supports;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, WorldEvent, AIR};

fn half_of(reg: &dyn BlockRegistry, id: BlockId) -> Option<Half> {
    half(&reg.def(id)?.name)
}

/// `id` 是不是床的任意一半。
pub(crate) fn is_bed(reg: &dyn BlockRegistry, id: BlockId) -> bool {
    half_of(reg, id).is_some()
}

/// 床尾放在 `at` 时床头的位置和方块；`block` 不是床尾返回 `None`。
pub(crate) fn head_of(
    reg: &dyn BlockRegistry,
    at: BlockPos,
    block: BlockId,
) -> Option<(BlockPos, BlockId)> {
    let found = half_of(reg, block).filter(|h| !h.head)?;
    Some((at.offset(found.offset), reg.lookup(&found.other)?))
}

/// 床头那一格空着、脚下实心、没站着人。
pub(crate) fn head_fits(
    world: &World,
    reg: &dyn BlockRegistry,
    head: BlockPos,
    body_overlap: impl Fn(BlockPos) -> bool,
) -> bool {
    let free = |b| b == AIR || (!reg.is_solid(b) && !reg.is_liquid(b) && !is_bed(reg, b));
    world.block(head).is_some_and(free)
        && world
            .block(head.offset([0, -1, 0]))
            .is_some_and(|b| supports(reg, b))
        && !body_overlap(head)
}

impl VoxelGame {
    /// 要放的是床尾、床头却放不下时记一条提示，返回 `true`。
    pub(crate) fn bed_blocked(
        &mut self,
        foot: BlockPos,
        block: BlockId,
        body_overlap: impl Fn(BlockPos) -> bool,
    ) -> bool {
        let Some((head, _)) = head_of(&*self.registry, foot, block) else {
            return false;
        };
        let world = self.dim.streamer.world();
        if head_fits(world, &*self.registry, head, body_overlap) {
            return false;
        }
        let why = mw_mod_terrain::BED_NO_ROOM.to_owned();
        self.life.pending_notices.push(why);
        true
    }

    /// 直接写路径放下床尾后补上床头。
    pub(crate) fn place_bed_head(&mut self, foot: BlockPos, block: BlockId) {
        if let Some((head, id)) = head_of(&*self.registry, foot, block) {
            self.set_block(head, id);
            self.dim.streamer.mark_interactive(head);
        }
    }
}

/// 拆掉 `at` 上的床（`broken` 是被拆的方块）时清掉另一半，不另外掉东西。
pub(crate) fn break_partner(
    world: &mut World,
    reg: &dyn BlockRegistry,
    at: BlockPos,
    broken: BlockId,
) -> bool {
    let Some(found) = half_of(reg, broken) else {
        return false;
    };
    let partner = at.offset(found.offset);
    let other = reg.lookup(&found.other);
    if other.is_none() || world.block(partner) != other {
        return false;
    }
    world.set_block_with(partner, AIR, reg);
    true
}

/// 爆炸、命令等直接改掉了半张床时，把剩下的一半清掉。
pub(crate) fn mend(world: &mut World, reg: &dyn BlockRegistry, events: &[WorldEvent]) {
    for event in events {
        let WorldEvent::BlockChanged { pos, old, new } = *event else {
            continue;
        };
        if old != new && world.block(pos) == Some(new) {
            break_partner(world, reg, pos, old);
        }
    }
}
