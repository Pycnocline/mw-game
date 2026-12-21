//! 每帧体素绘制准备与通道记录：取消 `INITIAL_DRAWN_CAP` 截断、按页合批与独立半透明池排序。
use super::batch::{self, DrawEntry};
use super::{gpu_buf, Globals, VoxelRenderer, VoxelStats};
use crate::gpu_timer::GpuTimer;
use crate::view::View;
use glam::Vec3;
use mw_scene::voxel::shadow::{shadow_matrix, sun_casts_shadows};
use mw_scene::voxel::sky::SkyState;
use mw_scene::voxel::Frustum;
use wgpu::*;

impl VoxelRenderer {
    /// Writes per-frame uniforms and picks all chunks inside the view without truncation.
    /// 剔除用不抖动的矩阵，画面静止时选择结果才能沿用。
    pub(crate) fn prepare(
        &mut self,
        device: &Device,
        queue: &Queue,
        view: &View,
        eye: Vec3,
        seconds: f32,
        sky: &SkyState,
    ) {
        let sky = self.sky_override.as_ref().unwrap_or(sky);
        let f = |c: [f32; 3], w: f32| [c[0], c[1], c[2], w];
        let (shadow_size, shadow_radius) =
            self.shadow.as_ref().map_or((1, 0.), |s| (s.size, s.radius));
        self.shadow_on = self.shadow.is_some()
            && (self.tier() != super::pack::Tier::Low
                || self.effects.has(super::effects::Effects::SHADOW))
            && sun_casts_shadows(sky.sun_dir);
        let (shadow_dirty, light_vp) =
            self.shadow_cache
                .update(self.shadow_on, eye, Vec3::from(sky.sun_dir), |e, s| {
                    shadow_matrix(e, s, shadow_radius, shadow_size)
                });
        self.shadow_dirty = shadow_dirty;
        let globals = Globals {
            view_proj: view.raster.to_cols_array(),
            inv_view_proj: view.raster.inverse().to_cols_array(),
            eye_time: eye.extend(seconds).to_array(),
            sun: f(sky.sun_dir, sky.daylight),
            fog: f(sky.fog, self.effects.packed()),
            range: [
                self.fog[0],
                self.fog[1],
                f32::from(self.active().srgb),
                view.mip_bias,
            ],
            zenith: f(sky.zenith, sky.dusk),
            horizon: f(sky.horizon, 0.),
            light_vp: light_vp.to_cols_array(),
            shadow: [
                f32::from(self.shadow_on),
                1. / shadow_size as f32,
                shadow_radius,
                0.,
            ],
        };
        queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));
        let frustum = Frustum::from_view_proj(view.steady);
        let centre =
            |k: &[i32; 3]| Vec3::new(k[0] as f32, k[1] as f32, k[2] as f32) * 16. + Vec3::splat(8.);
        let mut seen: Vec<([i32; 3], f32)> = self
            .chunks
            .iter()
            .filter(|(k, _)| {
                let o = k.map(|v| (v * 16) as f32);
                frustum.intersects_aabb(o, o.map(|v| v + 16.))
            })
            .map(|(k, _)| (*k, centre(k).distance_squared(eye)))
            .collect();
        let visible_chunks = seen.len();
        seen.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        // A chunk's position in this list is its slot in the growable origins
        // buffer (`first_instance`), preserving the `pack.rs` shader contract.
        self.opaque_draw = seen.iter().map(|s| s.0).collect();
        self.opaque_draw_set.clear();
        self.opaque_draw_set
            .extend(self.opaque_draw.iter().copied());
        let mut opaque_entries = Vec::with_capacity(seen.len());
        let mut translucent_entries = Vec::new();
        let data: Vec<[f32; 4]> = seen
            .iter()
            .enumerate()
            .map(|(slot, (key, dist_sq))| {
                let chunk = &self.chunks[key];
                if let Some(part) = &chunk.opaque {
                    opaque_entries.push(DrawEntry {
                        key: *key,
                        page: part.page,
                        dist_sq: *dist_sq,
                        first_index: part.first_index,
                        index_count: part.index_count,
                        base_vertex: part.base_vertex,
                        slot: slot as u32,
                    });
                }
                if let Some(part) = &chunk.translucent {
                    translucent_entries.push(DrawEntry {
                        key: *key,
                        page: part.page,
                        dist_sq: *dist_sq,
                        first_index: part.first_index,
                        index_count: part.index_count,
                        base_vertex: part.base_vertex,
                        slot: slot as u32,
                    });
                }
                let o = key.map(|v| (v * 16) as f32);
                [o[0], o[1], o[2], 0.]
            })
            .collect();
        if self
            .origins
            .write_bytes(device, queue, bytemuck::cast_slice(&data))
        {
            self.groups[2] =
                gpu_buf::origin_bind_group(device, &self.origin_layout, self.origins.buffer());
        }
        batch::sort_opaque(&mut opaque_entries);
        batch::build_batch_plan(&opaque_entries, &mut self.opaque_plan);
        batch::sort_translucent(&mut translucent_entries);
        batch::build_batch_plan(&translucent_entries, &mut self.translucent_plan);
        if let Some(args) = &mut self.indirect {
            args.opaque
                .write_bytes(device, queue, bytemuck::cast_slice(&self.opaque_plan.cmds));
            args.translucent.write_bytes(
                device,
                queue,
                bytemuck::cast_slice(&self.translucent_plan.cmds),
            );
        }
        let mdi = self.indirect.is_some();
        let draw_calls = self.opaque_plan.draw_calls(mdi)
            + usize::from(self.dynamic.has_draw())
            + self.translucent_plan.draw_calls(mdi);
        let (pages, arena_v, arena_i) = self.arena_stats();
        self.last_stats = VoxelStats::from_counts(
            visible_chunks,
            self.opaque_draw.len(),
            draw_calls,
            pages,
            arena_v,
            arena_i,
        )
        .with_shadow_redraws(self.shadow_cache.redraws());
        self.select_shadow_casters(device, queue, eye);
    }

    fn draw_sky(&self, pass: &mut RenderPass<'_>) {
        pass.set_pipeline(&self.active().sky);
        pass.set_bind_group(0, &self.groups[0], &[]);
        pass.draw(0..3, 0..1);
    }

    /// Records opaque chunks batched by page (front-to-back within each page),
    /// then the sky, then translucent chunks strictly back-to-front from their
    /// own arena pool. The sky comes after everything opaque so covered pixels
    /// skip its cloud shader, and before translucency so water blends over it.
    /// `timer` gets a stamp after each of those three parts.
    pub(crate) fn draw(&self, pass: &mut RenderPass<'_>, timer: Option<&GpuTimer>) {
        let mark = |pass: &mut RenderPass<'_>, stamp| {
            if let Some(t) = timer {
                t.mark_pass(pass, stamp);
            }
        };
        for translucent in [false, true] {
            if translucent {
                mark(pass, crate::gpu_timer::OPAQUE_END);
                self.draw_sky(pass);
                mark(pass, crate::gpu_timer::SKY_END);
            }
            pass.set_pipeline(if translucent {
                &self.active().translucent
            } else {
                &self.active().opaque
            });
            pass.set_bind_group(0, &self.groups[0], &[]);
            pass.set_bind_group(1, &self.groups[1], &[]);
            pass.set_bind_group(2, &self.groups[2], &[]);
            if let Some(shadow) = &self.shadow {
                pass.set_bind_group(3, &shadow.group, &[]);
            }
            if translucent {
                batch::record_plan(
                    pass,
                    &self.translucent_arena,
                    &self.translucent_plan,
                    self.indirect.as_ref().map(|args| args.translucent.buffer()),
                );
            } else {
                batch::record_plan(
                    pass,
                    &self.arena,
                    &self.opaque_plan,
                    self.indirect.as_ref().map(|args| args.opaque.buffer()),
                );
                if self.dynamic.has_draw() {
                    pass.set_bind_group(2, &self.dynamic_origin_group, &[]);
                    self.dynamic.draw(pass);
                }
            }
        }
        mark(pass, crate::gpu_timer::TRANSLUCENT_END);
    }
}
