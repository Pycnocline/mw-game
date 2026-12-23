//! 撞碎、撞断以后的收拾：掉落物、撞坏的地形和停稳的残骸。
use super::free;
use crate::game::VoxelGame;
use crate::survival::{Mode, Survival};
use mw_fleet::Outcome;
use mw_items::ItemStack;
use mw_world::{can_stand, BlockId, BlockPos, BlockRegistry, AIR};

impl VoxelGame {
    /// 把物理域移交的悬空重力方块簇交给车队做真实下落；失败的退回逐格兜底。
    pub(crate) fn launch_loose(&mut self) {
        let clusters = self.dim.physics.take_loose();
        if clusters.is_empty() {
            return;
        }
        if self.remote_life.is_some() || self.dim.spaces.yard.is_none() {
            let fallback: Vec<_> = clusters
                .iter()
                .flat_map(|c| c.iter().map(|&(p, _)| p))
                .collect();
            self.dim.physics.fall_in_grid(&fallback);
            return;
        }
        let mut fallback = Vec::new();
        for cluster in clusters {
            let cells: Vec<_> = cluster
                .iter()
                .map(|&(p, block)| (BlockPos::new(p[0], p[1], p[2]), block))
                .collect();
            let world = self.dim.streamer.world_mut();
            let spaces = &mut self.dim.spaces.spaces;
            let Some(yard) = self.dim.spaces.yard.as_mut() else {
                fallback.extend(cluster.iter().map(|&(p, _)| p));
                continue;
            };
            if yard
                .fleet
                .loose(world, spaces, &yard.catalog, &cells)
                .is_err()
            {
                fallback.extend(cluster.iter().map(|&(p, _)| p));
            }
        }
        if !fallback.is_empty() {
            self.dim.physics.fall_in_grid(&fallback);
        }
    }

    /// 撞碎的变成掉落物，撞坏的地形拆掉。
    pub(in crate::spaces) fn settle_outcome(
        &mut self,
        out: Outcome,
        mut survival: Option<&mut Survival<'_>>,
    ) {
        self.settle_cargo(&out, survival.as_deref_mut());
        let survival = survival.as_deref();
        let registry = self.registry.clone();
        for at in out.ground {
            let world = self.dim.streamer.world_mut();
            let block = world.block_or_air(at);
            // 装着东西的方块不撞坏，免得里面的东西没了。
            if registry.def(block).is_some_and(|d| d.usable) {
                continue;
            }
            world.set_block_with(at, AIR, &*registry);
            let above = at.offset([0, 1, 0]);
            let top = world.block_or_air(above);
            if top != AIR && !can_stand(&*world, &*registry, above, top) {
                world.set_block_with(above, AIR, &*registry);
            }
            let at = [at.x, at.y, at.z].map(|v| v as f32 + 0.5);
            self.drop_lost(block, at, survival);
        }
        for lost in &out.lost {
            self.drop_lost(lost.block, lost.at, survival);
        }
        self.tidy_bodies(&out.lost, &out.split);
    }

    fn drop_lost(&mut self, block: BlockId, at: [f32; 3], survival: Option<&Survival<'_>>) {
        let Some(s) = survival.filter(|s| s.mode == Mode::Survival) else {
            return;
        };
        if let Some(item) = self.bindings.drop_of(block) {
            self.drop_item(at, ItemStack::new(item, 1), s.items.max_stack(item), 0.5);
        }
    }

    pub(super) fn clear_wrecks(&mut self, survival: Option<&mut Survival<'_>>) {
        let registry = self.registry.clone();
        let Some(yard) = self.dim.spaces.yard.as_mut() else {
            return;
        };
        if yard.fleet.wrecks().is_empty() {
            return;
        }
        self.settle_works();
        let pre_poses = self.space_drop_poses();
        let Some(yard) = self.dim.spaces.yard.as_mut() else {
            return;
        };
        let world = self.dim.streamer.world_mut();
        let spaces = &mut self.dim.spaces.spaces;
        let cleared = yard
            .fleet
            .clear_wrecks(world, spaces, &yard.catalog, &|b| free(&*registry, b));
        self.evacuate_missing_drops(&pre_poses);
        for parked in &cleared.parked {
            self.move_cargo(&parked.moved, parked.turn, &[]);
        }
        let out = Outcome {
            lost: cleared.lost,
            ..Outcome::default()
        };
        self.settle_outcome(out, survival);
    }
}
