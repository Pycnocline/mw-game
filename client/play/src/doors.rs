//! 两格高木门的放置、开关、联动拆除与孤立上半格清理规则。

use mw_world::support::supports;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, WorldEvent, AIR};

/// 木门四个状态方块的编号集合。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoorIds {
    /// 下半格（关闭）。
    pub lower_closed: BlockId,
    /// 上半格（关闭）。
    pub upper_closed: BlockId,
    /// 下半格（打开）。
    pub lower_open: BlockId,
    /// 上半格（打开）。
    pub upper_open: BlockId,
}

impl DoorIds {
    /// 从注册表查找木门四个状态方块；任一缺失时返回 `None`。
    pub fn lookup(reg: &dyn BlockRegistry) -> Option<Self> {
        Some(Self {
            lower_closed: reg.lookup(mw_sandbox::doors::WOODEN_DOOR_LOWER_CLOSED)?,
            upper_closed: reg.lookup(mw_sandbox::doors::WOODEN_DOOR_UPPER_CLOSED)?,
            lower_open: reg.lookup(mw_sandbox::doors::WOODEN_DOOR_LOWER_OPEN)?,
            upper_open: reg.lookup(mw_sandbox::doors::WOODEN_DOOR_UPPER_OPEN)?,
        })
    }

    /// 判断 `id` 是否属于木门的任一状态。
    pub fn is_door(self, id: BlockId) -> bool {
        self.is_lower(id) || self.is_upper(id)
    }

    /// 判断 `id` 是否为木门下半格。
    pub fn is_lower(self, id: BlockId) -> bool {
        id == self.lower_closed || id == self.lower_open
    }

    /// 判断 `id` 是否为木门上半格。
    pub fn is_upper(self, id: BlockId) -> bool {
        id == self.upper_closed || id == self.upper_open
    }

    /// 判断 `id` 是否处于打开状态。
    pub fn is_open(self, id: BlockId) -> bool {
        id == self.lower_open || id == self.upper_open
    }

    /// 根据任一半的位置和编号，返回 `(下格位置, 下格编号, 上格位置, 上格编号)`。
    pub fn pair(
        self,
        pos: BlockPos,
        id: BlockId,
    ) -> Option<(BlockPos, BlockId, BlockPos, BlockId)> {
        if id == self.lower_closed {
            Some((
                pos,
                self.lower_closed,
                pos.offset([0, 1, 0]),
                self.upper_closed,
            ))
        } else if id == self.upper_closed {
            Some((
                pos.offset([0, -1, 0]),
                self.lower_closed,
                pos,
                self.upper_closed,
            ))
        } else if id == self.lower_open {
            Some((pos, self.lower_open, pos.offset([0, 1, 0]), self.upper_open))
        } else if id == self.upper_open {
            Some((
                pos.offset([0, -1, 0]),
                self.lower_open,
                pos,
                self.upper_open,
            ))
        } else {
            None
        }
    }

    /// 返回切换开关状态后的 `(下格编号, 上格编号)`。
    pub fn toggled_pair(self, id: BlockId) -> Option<(BlockId, BlockId)> {
        if id == self.lower_closed || id == self.upper_closed {
            Some((self.lower_open, self.upper_open))
        } else if id == self.lower_open || id == self.upper_open {
            Some((self.lower_closed, self.upper_closed))
        } else {
            None
        }
    }
}

fn replaceable(reg: &dyn BlockRegistry, ids: DoorIds, id: BlockId) -> bool {
    id == AIR || (!reg.is_solid(id) && !reg.is_liquid(id) && !ids.is_door(id))
}

/// 在 `at` 与其正上方两格能否放置关闭状态的木门。
///
/// 需要脚下为整格实心支撑、两格都已加载且可替换、且不与玩家身体重叠。
pub fn can_place_door(
    world: &World,
    reg: &dyn BlockRegistry,
    at: BlockPos,
    body_overlap: impl Fn(BlockPos) -> bool,
) -> bool {
    let Some(ids) = DoorIds::lookup(reg) else {
        return false;
    };
    let below = at.offset([0, -1, 0]);
    let upper = at.offset([0, 1, 0]);
    world.block(below).is_some_and(|b| supports(reg, b))
        && world.block(at).is_some_and(|b| replaceable(reg, ids, b))
        && world.block(upper).is_some_and(|b| replaceable(reg, ids, b))
        && !body_overlap(at)
        && !body_overlap(upper)
}

/// 在 `at` 与其正上方两格放置关闭状态的木门，条件见 [`can_place_door`]。
pub fn place_door(
    world: &mut World,
    reg: &dyn BlockRegistry,
    at: BlockPos,
    body_overlap: impl Fn(BlockPos) -> bool,
) -> bool {
    if !can_place_door(world, reg, at, body_overlap) {
        return false;
    }
    let Some(ids) = DoorIds::lookup(reg) else {
        return false;
    };
    world.set_block_with(at, ids.lower_closed, reg);
    world.set_block_with(at.offset([0, 1, 0]), ids.upper_closed, reg);
    true
}

/// 切换 `at` 处木门上下两格的开关状态；成功时返回 `Some(是否打开)`。
pub fn toggle_door(world: &mut World, reg: &dyn BlockRegistry, at: BlockPos) -> Option<bool> {
    let ids = DoorIds::lookup(reg)?;
    let id = world.block(at)?;
    let (lower_pos, lower_id, upper_pos, upper_id) = ids.pair(at, id)?;
    if world.block(lower_pos) != Some(lower_id) || world.block(upper_pos) != Some(upper_id) {
        return None;
    }
    let (new_lower, new_upper) = ids.toggled_pair(id)?;
    world.set_block_with(lower_pos, new_lower, reg);
    world.set_block_with(upper_pos, new_upper, reg);
    Some(ids.is_open(new_lower))
}

/// 拆除木门任一半时清除另一半（不产生额外掉落），返回是否实际清除了搭档格。
pub fn break_door_partner(
    world: &mut World,
    reg: &dyn BlockRegistry,
    at: BlockPos,
    broken_id: BlockId,
) -> bool {
    let Some(ids) = DoorIds::lookup(reg) else {
        return false;
    };
    let Some((lower_pos, lower_id, upper_pos, upper_id)) = ids.pair(at, broken_id) else {
        return false;
    };
    let (partner_pos, partner_id) = if ids.is_lower(broken_id) {
        (upper_pos, upper_id)
    } else {
        (lower_pos, lower_id)
    };
    if world.block(partner_pos) == Some(partner_id) {
        world.set_block_with(partner_pos, AIR, reg);
        true
    } else {
        false
    }
}

/// 根据世界方块变更事件，清理失去下半格的孤立木门上半格。
pub fn cleanup_orphaned_doors(world: &mut World, reg: &dyn BlockRegistry, events: &[WorldEvent]) {
    let Some(ids) = DoorIds::lookup(reg) else {
        return;
    };
    for event in events {
        if let WorldEvent::BlockChanged { pos, old, new } = *event {
            if ids.is_lower(old) && !ids.is_door(new) {
                let upper = pos.offset([0, 1, 0]);
                if world.block(upper).is_some_and(|b| ids.is_upper(b)) {
                    world.set_block_with(upper, AIR, reg);
                }
            }
        }
    }
}
