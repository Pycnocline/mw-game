//! 附着空间（大环与载具）内的掉落物物理步进：按有理 120 Hz 固定步推进，参考系样本与服务端同源。

use super::SpaceHost;
use crate::game::VoxelGame;
use glam::Vec3;
use mw_mod_drops::{
    outside_vehicle_bounds, release_to_outer_vel, DropEnv, DropLocation, Field, MaterialDef,
    MaterialId, DEFAULT_DIM, DROPS_ID,
};
use mw_motion::{Pose, Time};
use mw_physics::FIXED_DT;
use mw_space_store::{Space, SpaceKey};
use mw_space_walk::ring_shape_of;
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
    pub(super) fn drop_env(&self, key: SpaceKey, step_ms: u64) -> Option<DropEnv> {
        let space = self.spaces.get(key)?;
        if let Some(ring) = self.rings.get(&key) {
            let now = Time::from_ms(i64::try_from(step_ms).unwrap_or(i64::MAX));
            let ext_g = self.ring_external_gravity(key, mw_physics::DEFAULT_BASE_GRAVITY);
            let shape = ring_shape_of(space);
            let (placed, sample) = ring.frame_sample_for(shape, now, ext_g)?;
            return Some(DropEnv::vacuum(sample).with_grid(placed.grid));
        }
        let sample = self.yard.as_ref()?.fleet.frame_sample(key)?;
        Some(DropEnv::vacuum(sample))
    }
}

/// 把附着空间局部位置与速度连续换算到外层世界（经 `release_to_outer_vel` 只叠加一次表面速度）。
pub(in crate::spaces) fn release_drop_to_outer(
    pos: [f32; 3],
    vel: [f32; 3],
    pose: Pose,
) -> ([f32; 3], [f32; 3]) {
    let outer_pos = pose.point_out(pos.map(f64::from));
    let vel_local_in_outer = pose.way_out(vel.map(f64::from));
    let surface_vel = pose.surface_velocity(outer_pos);
    let outer_vel = release_to_outer_vel(vel_local_in_outer, surface_vel);
    (outer_pos.map(|v| v as f32), outer_vel.map(|v| v as f32))
}

impl VoxelGame {
    /// 按有理 120 Hz 固定物理步推进所有含掉落物的附着空间（大环与载具）。
    ///
    /// 步序号按 `ms * 3 / 25` 与服务端 `mw-mod-drops` 对齐，参考系样本与服务端同源。
    /// 若空间已不存在，先把名下掉落物转回外层世界，避免永久滞留不可拾取。
    pub(crate) fn step_active_space_drops(&mut self, from_ms: u64, to_ms: u64) {
        if to_ms <= from_ms || self.dim.simulation.revision(DROPS_ID).is_none() {
            return;
        }
        let drops = self.dim.simulation.state().base.loose.all();
        let all_keys: BTreeSet<SpaceKey> = drops
            .iter()
            .filter_map(|d| {
                let loc = drops.location_of(d.id);
                let id = (loc.dim == DEFAULT_DIM).then_some(loc.space).flatten()?;
                let expected = DropLocation::in_space(DEFAULT_DIM, id);
                loc.same_space(&expected).then_some(SpaceKey(id))
            })
            .collect();
        if all_keys.is_empty() {
            return;
        }
        let mut keys = Vec::new();
        let mut gone = Vec::new();
        for key in all_keys {
            if self.dim.spaces.spaces.get(key).is_some() {
                keys.push(key);
            } else {
                gone.push(key);
            }
        }
        for key in gone {
            self.evacuate_space_drops(key, None);
        }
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
                if let Some(env) = self.dim.spaces.drop_env(key, step_ms) {
                    self.step_space_drops(key, &env, dt);
                }
            }
        }
    }

    /// 人在附着空间里时，身边可捡的掉落往身上吸；返回动作钩子发拾取请求要用的
    /// 空间位置与局部眼睛位置。真正入包仍走 `mw-actions` 的 `Pickup`，与地面一致。
    pub(crate) fn pull_rider_drops(&mut self, dt: f32) -> Option<(DropLocation, Vec3)> {
        let (key, inner) = self.on_space_motion()?;
        let loc = DropLocation::in_space(DEFAULT_DIM, key.0);
        let eye = inner.pos.as_vec3() + Vec3::Y * self.player().body.eye_height;
        let body = crate::actions::body(eye).to_array();
        let drops = self.dim.simulation.edit(DROPS_ID)?.base.loose.drops_mut();
        // 只吸不收：`accept` 原样退回，件数不变。
        drops.collect_in(&loc, body, dt, &mut |_, n| n);
        Some((loc, eye))
    }

    /// 推进指定附着空间内的掉落物（仅读取该空间的局部方块与给定的参考系环境）。
    ///
    /// 推进后若载具上的掉落物离开载具包围盒，按连续位置与速度转回外层世界。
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
        self.release_exited_vehicle_drops(key);
    }

    /// 记录当前含有掉落物的附着空间姿态，供停车/撞毁/拆环前留存交接基准。
    pub(in crate::spaces) fn space_drop_poses(&self) -> Vec<(SpaceKey, Pose)> {
        if self.dim.simulation.revision(DROPS_ID).is_none() {
            return Vec::new();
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
            return Vec::new();
        }
        let now = Time::from_ms(i64::try_from(self.dim.simulation.now_ms()).unwrap_or(i64::MAX));
        keys.into_iter()
            .filter_map(|key| {
                let pose = if let Some(ring) = self.dim.spaces.rings.get(&key) {
                    let space = self.dim.spaces.spaces.get(key)?;
                    ring.placed_for(mw_space_walk::ring_shape_of(space), now)?
                        .pose
                } else {
                    self.dim.spaces.yard.as_ref()?.fleet.pose(key)?
                };
                Some((key, pose))
            })
            .collect()
    }

    /// 把已消失空间名下的全部掉落物转回外层世界，一件不少。
    pub(in crate::spaces) fn evacuate_space_drops(&mut self, key: SpaceKey, pose: Option<Pose>) {
        if self.dim.simulation.revision(DROPS_ID).is_none() {
            return;
        }
        let loc = DropLocation::in_space(DEFAULT_DIM, key.0);
        let drops = self.dim.simulation.state().base.loose.all();
        let moving: Vec<_> = drops
            .iter()
            .filter(|d| drops.is_in(d.id, &loc))
            .map(|d| {
                let (pos, vel) = match pose {
                    Some(p) => release_drop_to_outer(d.pos, d.vel, p),
                    None => (d.pos, d.vel),
                };
                (d.id, pos, vel)
            })
            .collect();
        if moving.is_empty() {
            return;
        }
        if let Some(state) = self.dim.simulation.edit(DROPS_ID) {
            let sys = state.base.loose.drops_mut();
            let overworld = DropLocation::overworld();
            for (id, pos, vel) in moving {
                sys.transfer_to(id, overworld.clone(), pos, vel);
            }
        }
    }

    /// 批量迁出一组已消失空间的掉落物，优先使用消失前记录的姿态。
    pub(in crate::spaces) fn evacuate_gone_drops(
        &mut self,
        gone: &[SpaceKey],
        pre_poses: &[(SpaceKey, Pose)],
    ) {
        for &key in gone {
            let pose = pre_poses
                .iter()
                .find_map(|(k, p)| (*k == key).then_some(*p));
            self.evacuate_space_drops(key, pose);
        }
    }

    /// 迁出 `pre_poses` 中所有已从 `self.dim.spaces.spaces` 移除的空间名下的掉落物。
    pub(in crate::spaces) fn evacuate_missing_drops(&mut self, pre_poses: &[(SpaceKey, Pose)]) {
        let gone: Vec<_> = pre_poses
            .iter()
            .filter(|(k, _)| self.dim.spaces.spaces.get(*k).is_none())
            .map(|(k, _)| *k)
            .collect();
        self.evacuate_gone_drops(&gone, pre_poses);
    }

    /// 把已经离开指定载具包围盒的掉落物按连续位置与速度转回外层世界。
    fn release_exited_vehicle_drops(&mut self, key: SpaceKey) {
        if self.dim.spaces.rings.contains_key(&key) {
            return;
        }
        let Some((pose, bounds)) = self
            .dim
            .spaces
            .yard
            .as_ref()
            .and_then(|y| Some((y.fleet.pose(key)?, y.fleet.bounds(key)?)))
        else {
            return;
        };
        let loc = DropLocation::in_space(DEFAULT_DIM, key.0);
        let drops = self.dim.simulation.state().base.loose.all();
        let exited: Vec<_> = drops
            .iter()
            .filter(|d| drops.is_in(d.id, &loc) && outside_vehicle_bounds(d.pos, bounds))
            .map(|d| {
                let (pos, vel) = release_drop_to_outer(d.pos, d.vel, pose);
                (d.id, pos, vel)
            })
            .collect();
        if exited.is_empty() {
            return;
        }
        if let Some(state) = self.dim.simulation.edit(DROPS_ID) {
            let sys = state.base.loose.drops_mut();
            let overworld = DropLocation::overworld();
            for (id, pos, vel) in exited {
                sys.transfer_to(id, overworld.clone(), pos, vel);
            }
        }
    }
}
