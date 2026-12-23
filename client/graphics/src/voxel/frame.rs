//! 每帧体素绘制准备与通道记录：选出可见区块、按页合批，只重写变过的缓冲。
use super::cull::CullFrame;
use super::select::Change;
use super::{batch, gpu_buf, Globals, VoxelRenderer, VoxelStats, ORIGIN_BYTES};
use crate::gpu_timer::GpuTimer;
use crate::view::View;
use glam::{Mat4, Vec3};
use mw_scene::voxel::shadow::{shadow_matrix, sun_casts_shadows};
use mw_scene::voxel::sky::SkyState;
use std::time::{Duration, Instant};
use wgpu::*;

/// 区块准备各段在时间线里的名字，次序同 [`crate::DrawDetail`]。
const PREPARE: [&str; 4] = [
    "draw.scene.cull",
    "draw.scene.sort",
    "draw.scene.batch",
    "draw.scene.write",
];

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
        let mut sky = *self.sky_override.as_ref().unwrap_or(sky);
        if self.caps().deferred {
            sky = self.heavens.update(queue, &sky);
        }
        let f = |c: [f32; 3], w: f32| [c[0], c[1], c[2], w];
        let (shadow_size, shadow_radius) =
            self.shadow.as_ref().map_or((1, 0.), |s| (s.size, s.radius));
        self.fit_mixed_shadows(device);
        self.shadow_on = self.shadow.is_some()
            && self.effects.has(super::effects::Effects::SHADOW)
            && sun_casts_shadows(sky.sun_dir);
        self.ready_overlay(device);
        let far_on = self.shadow_on && self.shadow.as_ref().is_some_and(|s| s.has_far);
        let (far_size, far_radius) = super::shadow::FAR;
        let maps = [
            (self.shadow_on, shadow_radius, shadow_size),
            (far_on, far_radius, far_size),
        ];
        let mut light = [Mat4::IDENTITY; 2];
        for (i, (on, radius, size)) in maps.into_iter().enumerate() {
            let busy = i > 0 && self.casters[0].dirty;
            let layer = &mut self.casters[i];
            (layer.dirty, light[i]) =
                layer
                    .cache
                    .update(on, busy, eye, Vec3::from(sky.sun_dir), |e, s| {
                        shadow_matrix(e, s, radius, size)
                    });
        }
        let cabin = self.spaces.cabin();
        let (fog_rgb, fog_range) = self.fog(sky.fog, self.fog);
        let globals = Globals {
            view_proj: view.raster.to_cols_array(),
            inv_view_proj: view.raster.inverse().to_cols_array(),
            eye_time: eye.extend(seconds).to_array(),
            sun: f(sky.sun_dir, sky.daylight),
            fog: f(fog_rgb, self.effects.packed()),
            range: [
                fog_range[0],
                fog_range[1],
                f32::from(view.encoding as u8),
                view.mip_bias,
            ],
            zenith: f(sky.zenith, sky.dusk),
            horizon: f(sky.horizon, 0.),
            light_vp: light[0].to_cols_array(),
            shadow: [
                f32::from(self.shadow_on),
                1. / shadow_size as f32,
                shadow_radius,
                sky.overcast,
            ],
            far_vp: light[1].to_cols_array(),
            far: [f32::from(far_on), 1. / far_size as f32, far_radius, sky.wet],
            held: {
                let [x, y, z, w] = self.hand_lamp;
                let [x, y, z] = self.origin.local(glam::DVec3::new(x, y, z)).to_array();
                [x, y, z, w as f32]
            },
            origin: {
                let [x, z] = self.origin.shader_units();
                [x, 0, z, view.turn as i32]
            },
            eye_proj: view.eye_proj.to_cols_array(),
            inv_eye_proj: view.eye_proj.inverse().to_cols_array(),
            cabin: cabin.map_or(Mat4::IDENTITY, |c| c.0).to_cols_array(),
            cabin_half: cabin.map_or([0.; 4], |c| c.1.extend(1.).to_array()),
        };
        self.globals_now = globals;
        queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));
        if let Some(shadow) = &self.shadow {
            let local = f64::from(seconds);
            let since = self.cloud_clock.start(local);
            let units = self.origin.units();
            shadow.clouds.drift(queue, units, since + local);
        }
        queue.write_buffer(&self.lens, 0, bytemuck::bytes_of(&view.rays));
        let mut times = [Duration::ZERO; 4];
        let mut mark = Instant::now();
        let mut lap = |i: usize| {
            let now = Instant::now();
            times[i] += now - mark;
            mw_trace::past(PREPARE[i], mark, now);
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
                self.groups[2] = gpu_buf::origin_bind_group(
                    device,
                    &self.origin_layout,
                    self.origins.buffer(),
                    &self.spaces.rest,
                );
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
        self.spaces
            .prepare(device, queue, &self.origin_layout, view.steady, eye);
        lap(3);
        self.prepare_times = times;
        let [moving, moving_calls] = self.spaces.counts();
        let seen = self.selection.len() + moving;
        let mdi = self.indirect.is_some();
        let draw_calls = opaque.draw_calls(mdi)
            + usize::from(self.dynamic.has_draw())
            + self.parts.draws()
            + translucent.draw_calls(mdi)
            + moving_calls;
        let (pages, vertices) = self.arena_stats();
        self.last_stats = VoxelStats::from_counts(seen, seen, draw_calls, pages, vertices)
            .with_shadow_redraws(self.casters.iter().map(|c| c.cache.redraws()).sum());
        self.select_shadow_casters(device, queue, eye);
    }

    pub(super) fn draw_sky(&self, pass: &mut RenderPass<'_>) {
        self.bind(pass, &self.active().sky);
        pass.draw(0..3, 0..1);
    }

    /// Records opaque chunks batched by page (front-to-back within each page),
    /// then the sky, then translucent chunks strictly back-to-front from their
    /// own arena pool. The sky comes after everything opaque so covered pixels
    /// skip its cloud shader, and before translucency so water blends over it.
    /// `timer` gets a mark after each of those three parts.
    pub(crate) fn draw(
        &self,
        pass: &mut RenderPass<'_>,
        timer: Option<&GpuTimer>,
        far: impl FnOnce(&mut RenderPass<'_>),
    ) {
        self.draw_opaque(pass, self.opaque_args());
        self.draw_rest(pass, timer, far);
    }

    /// 不透明物体的管线。最高档第 1 组还带材质图。
    pub(super) fn bind_solid(&self, pass: &mut RenderPass<'_>, pipeline: &RenderPipeline) {
        self.bind(pass, pipeline);
        if let Some(group) = self.surfaces.group().filter(|_| self.caps().deferred) {
            pass.set_bind_group(1, group, &[]);
        }
    }

    pub(super) fn bind(&self, pass: &mut RenderPass<'_>, pipeline: &RenderPipeline) {
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.groups[0], &[]);
        pass.set_bind_group(1, &self.groups[1], &[]);
        pass.set_bind_group(2, &self.groups[2], &[]);
        if let Some(shadow) = &self.shadow {
            pass.set_bind_group(3, &shadow.group, &[]);
        }
    }

    /// 不剔除时的间接参数。
    pub(crate) fn opaque_args(&self) -> Option<&Buffer> {
        self.indirect.as_ref().map(|args| args.opaque.buffer())
    }

    /// 不透明区块。`indirect` 是间接参数，排布须与本帧的批计划一致。
    pub(crate) fn draw_opaque(&self, pass: &mut RenderPass<'_>, indirect: Option<&Buffer>) {
        self.bind_solid(pass, &self.active().opaque);
        batch::record_plan(pass, &self.arena, &self.selection.opaque, indirect);
    }

    /// 会动的格子，掉落物、生物等动态模型，成批的机器部件，以及玻璃的边框。
    pub(crate) fn draw_models(&self, pass: &mut RenderPass<'_>) {
        if !self.spaces.all.is_empty() {
            self.bind_solid(pass, &self.active().opaque);
            self.record_spaces(pass);
        }
        if self.dynamic.has_draw() {
            self.bind_solid(pass, &self.active().opaque);
            pass.set_bind_group(2, &self.dynamic_origin_group, &[]);
            self.dynamic.draw(pass);
        }
        self.draw_parts(pass);
        if let Some(frames) = self
            .active()
            .frames
            .as_ref()
            .filter(|_| self.sheets().clear)
        {
            self.bind_solid(pass, frames);
            self.record_frames(pass, &self.selection.frames);
        }
    }

    /// 半透明方块里实心的部分：玻璃的边框。管线和绑定组已经设好。
    pub(super) fn record_frames(&self, pass: &mut RenderPass<'_>, plan: &batch::BatchPlan) {
        batch::record_plan(pass, &self.translucent_arena, plan, None);
        self.record_clear_spaces(pass, 2);
    }

    /// 不透明区块之后的部分：动态网格、`far` 画的远处景物、天空、半透明区块。
    pub(crate) fn draw_rest(
        &self,
        pass: &mut RenderPass<'_>,
        timer: Option<&GpuTimer>,
        far: impl FnOnce(&mut RenderPass<'_>),
    ) {
        self.draw_models(pass);
        if let Some(t) = timer {
            t.mark_pass(pass, "opaque");
        }
        far(pass);
        self.draw_air(pass, timer);
    }

    /// 天空、半透明区块、能量光束和雨。
    pub(crate) fn draw_air(&self, pass: &mut RenderPass<'_>, timer: Option<&GpuTimer>) {
        if let Some(t) = timer {
            t.open(pass);
        }
        self.sky_probe.around(pass, |pass| self.draw_sky(pass));
        if let Some(t) = timer {
            t.mark_pass(pass, "sky");
            t.open(pass);
        }
        self.draw_crack(pass);
        self.bind(pass, &self.active().translucent);
        batch::record_plan(
            pass,
            &self.translucent_arena,
            &self.selection.translucent,
            self.indirect.as_ref().map(|args| args.translucent.buffer()),
        );
        self.record_clear_spaces(pass, 2);
        self.draw_plumes(pass);
        self.draw_energy(pass);
        self.draw_particles(pass);
        self.draw_rain(pass);
        if let Some(t) = timer {
            t.mark_pass(pass, "translucent");
        }
    }

    /// 本帧的剔除输入；没有间接多绘或没有不透明区块时为 `None`。
    pub(crate) fn cull_frame(&self, eye_proj: Mat4, eye: Vec3) -> Option<CullFrame<'_>> {
        let commands = &self.selection.opaque.cmds;
        (self.indirect.is_some() && !commands.is_empty()).then(|| CullFrame {
            commands,
            revision: self.selection.revision(),
            origins: self.origins.buffer(),
            eye_proj,
            eye,
        })
    }
}
