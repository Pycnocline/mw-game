//! 在附着空间里挖和放。只认不需要后台运转的普通方块。
use super::SpaceHost;
use crate::game::VoxelGame;
use crate::survival::{Hand, Mode, Survival};
use mw_player::{FrameInput, FrameOutput, MiningEvent, UseAction};
use mw_space_store::SpaceKey;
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
    /// 推进指定附着空间内的掉落物（仅读取该空间的局部方块与给定的参考系环境）。
    pub fn step_space_drops(&mut self, key: SpaceKey, env: &mw_mod_drops::DropEnv, dt: f32) {
        struct SpaceField<'a> {
            space: &'a mw_space_store::Space,
            reg: &'a dyn BlockRegistry,
        }
        impl mw_mod_drops::Field for SpaceField<'_> {
            fn solid(&self, c: [i32; 3]) -> bool {
                let b = self.space.get(BlockPos::new(c[0], c[1], c[2]));
                self.reg.is_solid(b) && !self.reg.is_liquid(b)
            }
            fn wet(&self, c: [i32; 3]) -> bool {
                let b = self.space.get(BlockPos::new(c[0], c[1], c[2]));
                self.reg.is_liquid(b)
            }
            fn flow(&self, _c: [i32; 3]) -> [f32; 2] {
                [0.0; 2]
            }
            fn material_id(&self, c: [i32; 3]) -> mw_mod_drops::MaterialId {
                let b = self.space.get(BlockPos::new(c[0], c[1], c[2]));
                crate::loose::block_material(self.reg, Some(b)).0
            }
            fn material(&self, c: [i32; 3]) -> mw_mod_drops::MaterialDef {
                let b = self.space.get(BlockPos::new(c[0], c[1], c[2]));
                crate::loose::block_material(self.reg, Some(b)).1
            }
        }
        let Some(space) = self.dim.spaces.spaces.get(key) else {
            return;
        };
        let loc = mw_mod_drops::DropLocation::in_space(mw_mod_drops::DEFAULT_DIM, key.0);
        let reg = self.registry.as_ref();
        let field = SpaceField { space, reg };
        if let Some(state) = self.dim.simulation.edit(mw_mod_drops::DROPS_ID) {
            let items = &state.base.items;
            let limit = |item: u32| crate::dropped::max_stack_or(items, item);
            state
                .base
                .loose
                .drops_mut()
                .step_in(&loc, dt, env, &field, &limit);
        }
    }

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
        let vehicle = self.dim.spaces.yard.as_ref();
        let at = match vehicle.is_some_and(|y| y.fleet.pose(key).is_some()) {
            true => self.strip_body(key, at),
            false => at,
        };
        if !self.can_unpack(key, at, survival.as_deref()) {
            notices.push(crate::i18n::tr("play.vehicle.bag_full"));
            return;
        }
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
        self.hand_out(inside, feet, true, survival.as_deref_mut());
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
            // 优先直接进背包；放不下的留在当前附着空间/舱内（局部坐标），不退回主世界。
            let item = self.bindings.drop_of(old);
            let rest = s.give_all(item.map(|i| mw_items::ItemStack::new(i, 1)));
            if !rest.is_empty() {
                let loc = mw_mod_drops::DropLocation::in_space(mw_mod_drops::DEFAULT_DIM, key.0);
                if let Some(state) = self.dim.simulation.edit(mw_mod_drops::DROPS_ID) {
                    let loose = &mut state.base.loose;
                    loose.drop_broken_in(loc, s.items, s.mode, &self.bindings, old, at);
                }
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
        if !self.dim.spaces.accepts(&*self.registry, key, block) {
            let ring = self.dim.spaces.rings.contains_key(&key);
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
        let old = space.get(at);
        if old == block
            || !can_stand(&*space, &*self.registry, at, block)
            || space.set(at, block).is_none()
        {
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

    /// 载具上改过一格后重算重量，挖断的部分分出去。改不了时把那一格换回 `old`，返回假。
    pub(super) fn reweigh(
        &mut self,
        key: SpaceKey,
        at: BlockPos,
        old: BlockId,
        survival: Option<&mut Survival<'_>>,
    ) -> bool {
        let host = &mut self.dim.spaces;
        let Some(yard) = host.yard.as_mut().filter(|y| y.fleet.pose(key).is_some()) else {
            return true;
        };
        yard.works.touch(key);
        match yard.fleet.edited(&mut host.spaces, &yard.catalog, key, at) {
            Some(out) => {
                self.settle_outcome(out, survival);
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
mod tests {
    use super::*;
    use crate::default_items;
    use mw_items::{ItemStack, PlayerInv};
    use mw_stream::StreamConfig;

    #[test]
    fn fill_space_skips_same_block_without_consuming() {
        let dir = std::env::temp_dir().join(format!("mw-fill-space-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cfg = StreamConfig {
            radius_h: 1,
            radius_v: 1,
            threads: 1,
            ..StreamConfig::default()
        };
        let mut game = VoxelGame::open(Some(dir.clone()), 7, cfg).unwrap();
        let (items, _) = default_items().unwrap();
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let stone_item = items.id("stone").unwrap();
        inv.inv.set(0, Some(ItemStack::new(stone_item, 3)));
        let dirt = game.registry().lookup("base:dirt").unwrap();
        let stone = game.registry().lookup("base:stone").unwrap();
        let plan = crate::RingPlan {
            center: [0.5, 400.0, 0.5],
            heading: 0.0,
            lap_seconds: 15.0,
            skin: [dirt, dirt, stone],
        };
        let key = game.spawn_ring(&plan).unwrap();
        let at = BlockPos::new(1, 1, 1);
        game.dim.spaces.spaces.get_mut(key).unwrap().set(at, stone);
        let mut notices = Vec::new();
        let mut survival = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        game.fill_space(
            key,
            at,
            (stone, Hand::Main),
            Some(&mut survival),
            &mut notices,
        );
        assert_eq!(inv.inv.get(0).map(|s| s.count), Some(3));
        assert_eq!(game.dim.spaces.spaces.get(key).unwrap().get(at), stone);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
