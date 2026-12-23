//! 附着空间（大环与载具）内的掉落物物理步进：按有理 120 Hz 固定步推进，参考系样本与服务端同源。

use super::SpaceHost;
use crate::game::VoxelGame;
use mw_mod_drops::{DropEnv, DropLocation, Field, MaterialDef, MaterialId, DEFAULT_DIM, DROPS_ID};
use mw_motion::Time;
use mw_physics::{FrameSample, FIXED_DT};
use mw_space_store::{Space, SpaceKey};
use mw_world::{BlockPos, BlockRegistry};
use std::collections::BTreeSet;

struct SpaceField<'a> {
    space: &'a Space,
    reg: &'a dyn BlockRegistry,
    physics: &'a mw_physics::PhysicsRegistry,
}

impl Field for SpaceField<'_> {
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

    fn material_id(&self, c: [i32; 3]) -> MaterialId {
        let b = self.space.get(BlockPos::new(c[0], c[1], c[2]));
        crate::loose::block_material_in(self.reg, Some(b), self.physics).0
    }

    fn material(&self, c: [i32; 3]) -> MaterialDef {
        let b = self.space.get(BlockPos::new(c[0], c[1], c[2]));
        crate::loose::block_material_in(self.reg, Some(b), self.physics).1
    }
}

impl SpaceHost {
    /// 为附着空间构造真实物理参考系样本（大环取解析 `Drive` 导数，载具取实际物理步状态）。
    ///
    /// 严禁使用渲染插值姿态 `shown`。
    pub(super) fn drop_frame_sample(&self, key: SpaceKey, step_ms: u64) -> Option<FrameSample> {
        self.spaces.get(key)?;
        if let Some(ring) = self.rings.get(&key) {
            let now = Time::from_ms(i64::try_from(step_ms).unwrap_or(i64::MAX));
            let ext_g = self.ring_external_gravity(key, mw_physics::DEFAULT_BASE_GRAVITY);
            return ring.frame_sample(now, ext_g).map(|(_, sample)| sample);
        }
        self.yard.as_ref()?.fleet.frame_sample(key)
    }
}

impl VoxelGame {
    /// 按有理 120 Hz 固定物理步推进所有含掉落物的附着空间（大环与载具）。
    ///
    /// 步序号按 `ms * 3 / 25` 与服务端 `mw-mod-drops` 对齐，参考系样本与服务端同源。
    pub(crate) fn step_active_space_drops(&mut self, from_ms: u64, to_ms: u64) {
        if to_ms <= from_ms || self.dim.simulation.revision(DROPS_ID).is_none() {
            return;
        }
        let drops = self.dim.simulation.state().base.loose.all();
        let keys: BTreeSet<SpaceKey> = drops
            .iter()
            .filter_map(|d| {
                let loc = drops.location_of(d.id);
                let id = (loc.dim == DEFAULT_DIM).then_some(loc.space).flatten()?;
                let expected = DropLocation::in_space(DEFAULT_DIM, id);
                loc.same_space(&expected).then_some(SpaceKey(id))
            })
            .collect();
        if keys.is_empty() {
            return;
        }
        let frame_idx = |ms: u64| u128::from(ms) * 3 / 25;
        let (f0, f1) = (frame_idx(from_ms), frame_idx(to_ms));
        if f1 <= f0 {
            return;
        }
        let dt = FIXED_DT as f32;
        for step in f0..f1 {
            let step_ms = ((step + 1) * 25).div_ceil(3) as u64;
            for &key in &keys {
                if let Some(sample) = self.dim.spaces.drop_frame_sample(key, step_ms) {
                    let env = DropEnv::vacuum(sample);
                    self.step_space_drops(key, &env, dt);
                }
            }
        }
    }

    /// 推进指定附着空间内的掉落物（仅读取该空间的局部方块与给定的参考系环境）。
    pub fn step_space_drops(&mut self, key: SpaceKey, env: &DropEnv, dt: f32) {
        let Some(space) = self.dim.spaces.spaces.get(key) else {
            return;
        };
        let loc = DropLocation::in_space(DEFAULT_DIM, key.0);
        let reg = self.registry.as_ref();
        let physics = self.physics.as_ref();
        let field = SpaceField {
            space,
            reg,
            physics,
        };
        if let Some(state) = self.dim.simulation.edit(DROPS_ID) {
            let items = &state.base.items;
            let limit = |item: u32| crate::dropped::max_stack_or(items, item);
            state
                .base
                .loose
                .drops_mut()
                .step_in(&loc, dt, env, &field, &limit);
        }
    }
}
