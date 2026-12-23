//! 掉落物对外的接口：丢出手里的东西、从别的模块落下物品、附着空间隔离投放与取回。

use crate::game::VoxelGame;
use crate::survival::Survival;
use glam::Vec3;
use mw_items::ItemStack;
use mw_mod_drops::{DropLocation, ItemDrop, DEFAULT_DIM};
use mw_space_store::SpaceKey;

impl VoxelGame {
    fn throw_origin(&self) -> (Vec3, Vec3) {
        let cam = self.player().camera();
        (cam.eye.as_vec3(), self.player().look.direction())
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
    /// 在附着空间内时保留玩家相对速度并按实际出手点位置生成在该空间内。
    /// 掉落物模块停用时为空操作。
    pub fn throw_stack(&mut self, stack: ItemStack) {
        if let Some((key, inner)) = self.on_space_motion() {
            let loc = DropLocation::in_space(DEFAULT_DIM, key.0);
            let eye = inner.pos.as_vec3() + Vec3::Y * self.player().body.eye_height;
            let forward = inner.look.direction();
            let mut start = eye + forward * 0.4;
            start.y -= 0.2;
            let mut vel = inner.vel + forward * 5.0;
            vel.y += 1.5;
            if let Some(state) = self.dim.simulation.edit(mw_mod_drops::DROPS_ID) {
                state
                    .base
                    .loose
                    .throw_in_with_vel(loc, start.to_array(), vel.to_array(), stack);
            }
            return;
        }
        let (eye, forward) = self.throw_origin();
        if let Some(state) = self.dim.simulation.edit(mw_mod_drops::DROPS_ID) {
            state.base.loose.throw(eye, forward, stack);
        }
    }

    /// 在指定附着空间/参考系内抛出一堆物品。
    pub fn throw_stack_in(
        &mut self,
        loc: DropLocation,
        eye: Vec3,
        forward: Vec3,
        stack: ItemStack,
    ) {
        if let Some(state) = self.dim.simulation.edit(mw_mod_drops::DROPS_ID) {
            state.base.loose.throw_in(loc, eye, forward, stack);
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

    /// 在指定空间/参考系的局部位置 `pos` 生成一堆物品，严格与其他空间隔离。
    pub fn drop_item_in(
        &mut self,
        loc: DropLocation,
        pos: [f32; 3],
        stack: ItemStack,
        max_stack: u32,
        delay: f32,
    ) {
        if let Some(state) = self.dim.simulation.edit(mw_mod_drops::DROPS_ID) {
            state.base.loose.drops_mut().scatter_in(
                loc,
                pos,
                stack.item.0,
                stack.count,
                max_stack,
                delay,
            );
        }
    }

    /// 从指定附着空间内拾取玩家附近的掉落物（严格不跨空间拾取）。
    pub fn collect_in_space(
        &mut self,
        key: SpaceKey,
        local_body: [f32; 3],
        dt: f32,
        s: &mut Survival<'_>,
    ) -> Vec<(u32, u32)> {
        let loc = DropLocation::in_space(DEFAULT_DIM, key.0);
        let Some(state) = self.dim.simulation.edit(mw_mod_drops::DROPS_ID) else {
            return Vec::new();
        };
        let mut accept = |item: u32, count: u32| {
            let stack = ItemStack::new(mw_items::ItemId(item), count);
            s.give_all(Some(stack))
                .into_iter()
                .map(|rem| rem.count)
                .sum()
        };
        state
            .base
            .loose
            .drops_mut()
            .collect_in(&loc, local_body, dt, &mut accept)
    }

    /// 查询掉落物所属的维度、附着空间与参考系标识。
    pub fn drop_location(&self, id: u64) -> DropLocation {
        self.dim.simulation.state().base.loose.all().location_of(id)
    }

    /// 仅迭代属于指定空间/参考系的本地掉落物。
    pub fn loose_items_in<'a>(
        &'a self,
        loc: &'a DropLocation,
    ) -> impl Iterator<Item = &'a ItemDrop> {
        let drops = self.dim.simulation.state().base.loose.all();
        drops.iter().filter(move |d| drops.is_in(d.id, loc))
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
