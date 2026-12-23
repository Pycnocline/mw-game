//! 在附着空间里挖和放。大环上还认箱子、熔炉、工作台和能离开地面运转的机器。
mod drops;

use super::SpaceHost;
use crate::game::VoxelGame;
use crate::survival::{Hand, Mode, Survival};
use mw_mod_drops::{DropLocation, DEFAULT_DIM};
use mw_player::{FrameInput, FrameOutput, MiningEvent, UseAction};
use mw_space_store::SpaceKey;
use mw_world::body::home_of;
use mw_world::{can_harvest, can_stand, BlockId, BlockPos, BlockRegistry, AIR};

impl SpaceHost {
    /// 能不能把这种方块放在 `key` 上。
    pub(super) fn accepts(
        &self,
        registry: &dyn BlockRegistry,
        key: SpaceKey,
        block: BlockId,
    ) -> bool {
        let yard = self.yard.as_ref();
        if self.rings.contains_key(&key) {
            mw_forge_ring::takes(registry, block) || yard.is_some_and(|y| y.carries(block))
        } else {
            yard.is_some_and(|y| y.takes(registry, block))
        }
    }
}

impl VoxelGame {
    pub(super) fn edit_space(
        &mut self,
        key: SpaceKey,
        out: &FrameOutput,
        input: &FrameInput,
        held: (Option<BlockId>, Hand),
        survival: Option<&mut Survival<'_>>,
        notices: &mut Vec<String>,
    ) {
        if matches!(out.mining, MiningEvent::Break(_)) || out.action.is_some() {
            self.dim.spaces.orphans.touched(key);
        }
        if let MiningEvent::Break(c) = out.mining {
            self.dig_space(key, BlockPos::new(c.x, c.y, c.z), input, survival, notices);
        } else if let (Some(UseAction::Place(c)), Some(hit), (Some(block), hand)) =
            (out.action, out.target, held)
        {
            let turn = self.placement_ctx(hit, &out.camera);
            let block = self.registry.placement(block, &turn);
            let at = BlockPos::new(c.x, c.y, c.z);
            self.fill_space(key, at, (block, hand), survival, notices);
        }
    }

    fn dig_space(
        &mut self,
        key: SpaceKey,
        at: BlockPos,
        input: &FrameInput,
        mut survival: Option<&mut Survival<'_>>,
        notices: &mut Vec<String>,
    ) {
        let Some(space) = self.dim.spaces.spaces.get_mut(key) else {
            return;
        };
        if space.get(at) == AIR {
            return;
        }
        let home = home_of(&*space, &*self.registry, at).map_or(at, |(home, _)| home);
        if !self.can_unpack(key, home, survival.as_deref()) {
            notices.push(crate::i18n::tr("play.vehicle.bag_full"));
            return;
        }
        let at = self.strip_body(key, at);
        let feet = self.dim.spaces.rider.outer_feet(&self.player);
        let feet = feet.map(|v| v as f32);
        let world_at = self.dim.spaces.world_center(key, at);
        let Some(old) = self
            .dim
            .spaces
            .spaces
            .get_mut(key)
            .and_then(|s| s.set(at, AIR))
        else {
            return;
        };
        if !self.reweigh(key, at, old, survival.as_deref_mut()) {
            return;
        }
        if let Some(world_at) = world_at {
            self.dim.spaces.note_break(old, world_at);
        }
        let inside = self.unpack(key, at);
        // 装不下的留在原处；最后一格挖掉、空间没了，就落在人脚下。
        let mid = [at.x, at.y, at.z].map(|v| v as f32 + 0.5);
        let here = self.dim.spaces.spaces.get(key).is_some();
        // 站在车外拆的，或者底下没东西接住的，落到外面。大环只有站在上面才改得了。
        let ring = self.dim.spaces.rings.contains_key(&key);
        let aboard = self.dim.spaces.rider.current() == Some(key);
        let caught = |s| mw_fleet::catches(s, at, |_, b| self.registry.is_solid(b));
        let caught = self.dim.spaces.spaces.get(key).is_some_and(caught);
        let outside = world_at.filter(|_| !(ring || aboard && caught));
        let spot = match outside {
            Some(at) => (None, at),
            None if here => (Some(key), mid),
            None => (None, feet),
        };
        self.hand_out(inside, spot, true, survival.as_deref_mut());
        let Some(space) = self.dim.spaces.spaces.get_mut(key) else {
            return;
        };
        // 没了支撑的花草跟着消失。
        let above = at.offset([0, 1, 0]);
        let top = space.get(above);
        if top != AIR && !can_stand(&*space, &*self.registry, above, top) {
            space.set(above, AIR);
        }
        let tool = survival.as_ref().and_then(|s| s.inv.held());
        let gives = can_harvest(self.registry.harvest(old), input.held_tool);
        if let Some(s) = survival
            .as_deref_mut()
            .filter(|s| gives && s.mode == Mode::Survival)
        {
            // 生存挖掘产物先落在方块位置（400 ms 延迟），不直接入包。人在里面就落在里面。
            let (loc, at) = match outside {
                Some(p) => {
                    let [x, y, z] = p.map(|v| v.floor() as i32);
                    (DropLocation::overworld(), BlockPos::new(x, y, z))
                }
                None => (DropLocation::in_space(DEFAULT_DIM, key.0), at),
            };
            if let Some(state) = self.dim.simulation.edit(mw_mod_drops::DROPS_ID) {
                let loose = &mut state.base.loose;
                loose.drop_broken_in(
                    loc,
                    self.registry.as_ref(),
                    s.items,
                    s.mode,
                    &self.bindings,
                    old,
                    at,
                );
            }
        }
        self.direct_finish(at, Some(old), tool, survival, notices, false);
    }

    fn fill_space(
        &mut self,
        key: SpaceKey,
        at: BlockPos,
        (block, hand): (BlockId, Hand),
        mut survival: Option<&mut Survival<'_>>,
        notices: &mut Vec<String>,
    ) {
        let ring = self.dim.spaces.rings.contains_key(&key);
        let fits = self.dim.spaces.accepts(&*self.registry, key, block);
        if !(fits || ring && self.works_on_ring(block)) {
            notices.push(crate::i18n::tr(match ring {
                true => "play.space.not_yet",
                false => "play.vehicle.no_fit",
            }));
            return;
        }
        #[cfg(feature = "factory")]
        if survival
            .as_deref()
            .is_some_and(|s| s.mode != Mode::Creative)
        {
            if let Some(why) = self.place_blocked(block) {
                notices.push(why.to_owned());
                return;
            }
        }
        let Some(space) = self.dim.spaces.spaces.get_mut(key) else {
            return;
        };
        if ring {
            if let Err(msg) = super::ring::check_ring_place(space, at) {
                notices.extend(msg);
                return;
            }
        }
        let old = space.get(at);
        if old == block || !can_stand(&*space, &*self.registry, at, block) {
            return;
        }
        let Some(fills) = self.body_room(key, at, block) else {
            notices.push(crate::i18n::tr("play.space.no_room"));
            return;
        };
        for (cell, fill) in fills {
            self.dim.spaces.put_cell(key, cell, fill);
        }
        let space = self.dim.spaces.spaces.get_mut(key);
        if space.and_then(|s| s.set(at, block)).is_none() {
            return;
        }
        if !self.reweigh(key, at, old, survival.as_deref_mut()) {
            return;
        }
        self.dim.spaces.note_place(key, at, block);
        if let Some(s) = survival {
            s.consume_from(hand);
        }
    }

    /// 改过一格后告诉工厂；载具还要重算重量，挖断的部分分出去。改不了时把那一格换回 `old`，返回假。
    pub(super) fn reweigh(
        &mut self,
        key: SpaceKey,
        at: BlockPos,
        old: BlockId,
        survival: Option<&mut Survival<'_>>,
    ) -> bool {
        let pre_poses = self.space_drop_poses();
        let host = &mut self.dim.spaces;
        let Some(yard) = host.yard.as_mut().filter(|y| y.fleet.pose(key).is_some()) else {
            host.note_cell(key, at);
            return true;
        };
        host.works.touch(key);
        match yard.fleet.edited(&mut host.spaces, &yard.catalog, key, at) {
            Some(out) => {
                let gone = out.gone.clone();
                self.settle_outcome(out, survival);
                if !gone.is_empty() {
                    self.evacuate_gone_drops(&gone, &pre_poses);
                }
                true
            }
            None => {
                if let Some(space) = host.spaces.get_mut(key) {
                    space.set(at, old);
                }
                false
            }
        }
    }
}

#[cfg(test)]
mod tests;
