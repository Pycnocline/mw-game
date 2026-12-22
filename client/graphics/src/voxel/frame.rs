//! 每帧体素绘制准备与通道记录：选出可见区块、按页合批，只重写变过的缓冲。
use super::select::Change;
use super::{batch, gpu_buf, Globals, VoxelRenderer, VoxelStats, ORIGIN_BYTES};
use crate::gpu_timer::GpuTimer;
use crate::view::View;
use glam::Vec3;
use mw_scene::voxel::shadow::{shadow_matrix, sun_casts_shadows};
use mw_scene::voxel::sky::SkyState;
use std::time::{Duration, Instant};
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
        let mut times = [Duration::ZERO; 4];
        let mut mark = Instant::now();
        let mut lap = |i: usize| {
            let now = Instant::now();
            times[i] += now - mark;
            mark = now;
        };
        // A chunk's slot in the table is its index in the origins buffer
        // (`first_instance`), preserving the `pack.rs` shader contract.
        for slots in self.chunks.take_dirty() {
            let bytes = ORIGIN_BYTES as usize;
            if self.origins.write_range(
                device,
                queue,
                bytemuck::cast_slice(self.chunks.origins()),
                slots.start * bytes..slots.end * bytes,
            ) {
                self.groups[2] =
                    gpu_buf::origin_bind_group(device, &self.origin_layout, self.origins.buffer());
            }
        }
        lap(3);
        let change = self
            .selection
            .update(&self.chunks, view.steady, eye, &mut lap);
        let (opaque, translucent) = (&self.selection.opaque, &self.selection.translucent);
        if let Some(args) = self.indirect.as_mut().filter(|_| change == Change::Rebuilt) {
            args.opaque
                .write_bytes(device, queue, bytemuck::cast_slice(&opaque.cmds));
            args.translucent
                .write_bytes(device, queue, bytemuck::cast_slice(&translucent.cmds));
        }
        lap(3);
        self.prepare_times = times;
        let mdi = self.indirect.is_some();
        let draw_calls = opaque.draw_calls(mdi)
            + usize::from(self.dynamic.has_draw())
            + translucent.draw_calls(mdi);
        let (pages, arena_v, arena_i) = self.arena_stats();
        self.last_stats = VoxelStats::from_counts(
            self.selection.len(),
            self.selection.len(),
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
                    &self.selection.translucent,
                    self.indirect.as_ref().map(|args| args.translucent.buffer()),
                );
            } else {
                batch::record_plan(
                    pass,
                    &self.arena,
                    &self.selection.opaque,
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
