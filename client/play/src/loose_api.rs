//! 掉落物对外的接口：丢出手里的东西、从别的模块落下物品、给渲染看全部掉落物。

use crate::game::VoxelGame;
use crate::survival::Survival;
use glam::Vec3;
use mw_items::ItemStack;
use mw_mod_drops::ItemDrop;

impl VoxelGame {
    fn throw_origin(&self) -> (Vec3, Vec3) {
        let cam = self.player().camera();
        (cam.eye, self.player().look.direction())
    }

    /// 按 Q：丢出手持格的一件，`whole` 为真（Ctrl+Q）丢出整组。返回是否丢出了东西。
    /// 创造模式里手持格不减少，丢出的是凭空多出来的一份。
    /// 掉落物模块停用时返回 `false`，不扣除手持物品。
    pub fn throw_held(&mut self, s: &mut Survival<'_>, whole: bool) -> bool {
        if self
            .dim
            .simulation
            .revision(mw_mod_drops::DROPS_ID)
            .is_none()
        {
            return false;
        }
        // 地面格式尚不能承载完整数据，拒绝时必须保留手中物品。
        let Some(held) = s.inv.held().filter(|s| s.data.is_none()) else {
            return false;
        };
        let n = if whole { held.count } else { 1 };
        let stack = if s.mode == crate::Mode::Creative {
            Some(held.with_count(n))
        } else {
            s.inv.inv.take_from(s.inv.selected, n)
        };
        let Some(stack) = stack else {
            return false;
        };
        self.throw_stack(stack);
        true
    }

    /// 同 [`Self::throw_held`]，但把丢出做成 `Throw` 请求排队，下一步由动作钩子执行，
    /// 扣料与生成走同一套规则。返回是否排上了队。
    pub fn queue_throw_held(&mut self, s: &Survival<'_>, whole: bool) -> bool {
        if self
            .dim
            .simulation
            .revision(mw_mod_drops::DROPS_ID)
            .is_none()
        {
            return false;
        }
        let Some(held) = s.inv.held().filter(|s| s.data.is_none()) else {
            return false;
        };
        let look = &self.player().look;
        let aim = crate::encode_aim(look.yaw, look.pitch);
        self.queue_action(crate::Action::Throw {
            from: crate::FROM_HELD,
            count: if whole { held.count } else { 1 },
            aim,
        });
        true
    }

    /// 当前视线编成丢出请求用的两个角度。
    pub fn throw_aim(&self) -> [u16; 2] {
        let look = &self.player().look;
        crate::encode_aim(look.yaw, look.pitch)
    }

    /// 把一堆物品从玩家眼前丢出去，例如背包界面里拖到窗口外。
    /// 掉落物模块停用时为空操作。
    pub fn throw_stack(&mut self, stack: ItemStack) {
        let (eye, forward) = self.throw_origin();
        if let Some(state) = self.dim.simulation.edit(mw_mod_drops::DROPS_ID) {
            state.base.loose.throw(eye, forward, stack);
        }
    }

    /// 在世界里 `pos` 处落下一堆物品。地形线程（重力方块碎裂）和生命线程（死亡掉落）调用。
    /// 一堆装不下时按 `max_stack` 拆开，`delay` 秒内不能被捡起。
    /// 掉落物模块停用时为空操作。
    pub fn drop_item(&mut self, pos: [f32; 3], stack: ItemStack, max_stack: u32, delay: f32) {
        if let Some(state) = self.dim.simulation.edit(mw_mod_drops::DROPS_ID) {
            state
                .base
                .loose
                .drops_mut()
                .scatter(pos, stack.item.0, stack.count, max_stack, delay);
        }
    }

    /// 世界里全部的掉落物，渲染每帧读一次。
    pub fn loose_items(&self) -> impl Iterator<Item = &ItemDrop> {
        let local = self.dim.simulation.state().base.loose.all().iter();
        let remote = self
            .remote_life
            .iter()
            .flat_map(|s| s.drops.values().map(|(_, _, drop)| drop));
        local.chain(remote)
    }
}
