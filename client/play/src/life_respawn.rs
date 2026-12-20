//! 重生点与重生：个人重生点（含床绑定）带维度，死亡后回到绑定的维度。
//!
//! 重生点坐标属于 [`VoxelGame::respawn_dimension`]：设点或绑床时记下当时的活动维度。
//! 旧存档没有维度记录，视为主维度；绑定的维度不在表里就回主维度的世界出生点。

use crate::dimension_travel::Landing;
use crate::game::VoxelGame;
use glam::Vec3;
use mw_world::{BlockPos, BlockRegistry};
use mw_worldgen::dimension::DimensionId;

impl VoxelGame {
    /// 设重生点（脚底位置），属于当前活动维度。`None` 恢复为主维度的出生点；
    /// 位置或维度变化时清除床铺绑定。
    pub fn set_respawn(&mut self, at: Option<Vec3>) {
        let dim = if at.is_some() {
            self.dims.active().clone()
        } else {
            DimensionId::main()
        };
        if self.life.respawn != at || self.life.respawn_dim != dim {
            self.life.respawn_bed = None;
        }
        self.life.respawn = at;
        self.life.respawn_dim = dim;
    }

    /// 将重生点绑定到当前维度的床铺上方，并记录床位坐标供重生时校验。
    pub fn bind_bed_respawn(&mut self, bed_pos: BlockPos) {
        self.life.respawn = Some(crate::life::bed_feet(bed_pos));
        self.life.respawn_bed = Some(bed_pos);
        self.life.respawn_dim = self.dims.active().clone();
    }

    pub fn respawn_bed(&self) -> Option<BlockPos> {
        self.life.respawn_bed
    }

    pub fn respawn_override(&self) -> Option<Vec3> {
        self.life.respawn
    }

    /// 个人重生点所在的维度；没有个人重生点时也是主维度（世界出生点）。
    pub fn respawn_dimension(&self) -> &DimensionId {
        &self.life.respawn_dim
    }

    /// 重生坐标，属于 [`Self::respawn_dimension`]。
    pub fn respawn_point(&self) -> Vec3 {
        self.life.respawn.unwrap_or(self.admin.spawn)
    }

    /// 满血、补满饱腹回到重生点，必要时先换回绑定的维度；绑定的维度不存在或绑定的床已损坏时
    /// 回退到主维度的世界出生点并提示。
    pub fn respawn(&mut self) -> bool {
        if !self.life.vitals.is_dead() {
            return false;
        }
        self.life.vitals.respawn();
        self.life.hunger.refill();
        self.life.pending = None;
        let dim = self.life.respawn_dim.clone();
        if !self.dims.contains(&dim) {
            self.life.respawn = None;
            self.life.respawn_bed = None;
            self.life.respawn_dim = DimensionId::main();
            self.life
                .pending_notices
                .push(crate::i18n::tr("play.respawn.dim_missing"));
        }
        let target = self.life.respawn_dim.clone();
        self.respawn_into(&target);
        if let Some(bed_pos) = self.life.respawn_bed {
            let bed_id = self.registry.lookup(mw_sandbox::bed::BED_BLOCK);
            if self.block(bed_pos).is_some_and(|b| Some(b) != bed_id) {
                self.life.respawn = None;
                self.life.respawn_bed = None;
                self.life.respawn_dim = DimensionId::main();
                self.life
                    .pending_notices
                    .push(crate::i18n::tr("play.bed.missing"));
                self.respawn_into(&DimensionId::main());
            }
        }
        true
    }

    /// 换到 `dim` 并站在 [`Self::respawn_point`] 上。
    fn respawn_into(&mut self, dim: &DimensionId) {
        let at = Landing::At(self.respawn_point());
        if let Err(e) = self.go_to(dim, at) {
            self.life.pending_notices.push(e);
        }
    }
}
