use crate::cell::CellVec;
use crate::collide::Aabb;
use crate::ray::Hit;
use crate::voxel::VoxelView;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UseAction {
    /// 使用目标方块（面板、旋转等）。
    Use(CellVec),
    /// 在该格放置手持方块。
    Place(CellVec),
}

/// 右键决策。可使用的方块默认被使用，潜行加右键改为贴面放置。
/// 目标格已被占用或越界时不放置。`body` 是会被手持方块挤到的玩家身体，与它重叠时也不放置；
/// 手持方块不挡身体（火把、花草）时传 `None`，可以放在自己站的格子里。
pub fn right_click<V: VoxelView + ?Sized>(
    v: &V,
    hit: &Hit,
    sneak: bool,
    holds_block: bool,
    body: Option<&Aabb>,
) -> Option<UseAction> {
    if v.usable(hit.cell) && !sneak {
        return Some(UseAction::Use(hit.cell));
    }
    if !holds_block || hit.normal == CellVec::ZERO {
        return None;
    }
    // 对着花草放方块：直接替换它，不是放在它旁边。信号线、火把这类不能顶掉的，照样贴着放。
    let cell = if v.selectable(hit.cell) && v.replaceable(hit.cell) {
        hit.cell
    } else {
        hit.adjacent()
    };
    (v.replaceable(cell) && !body.is_some_and(|b| b.overlaps_cell(cell)))
        .then_some(UseAction::Place(cell))
}

/// 按下立即触发，按住则每隔 `delay` 秒再触发。
#[derive(Clone, Debug, Default)]
pub struct RepeatTimer {
    wait: f32,
}

impl RepeatTimer {
    pub fn tick(&mut self, pressed: bool, held: bool, delay: f32, dt: f32) -> bool {
        self.wait = (self.wait - dt).max(0.0);
        if pressed || (held && self.wait == 0.0) {
            self.wait = delay;
            return true;
        }
        false
    }

    /// 清空连发等待时间。
    pub fn reset(&mut self) {
        self.wait = 0.0;
    }
}
