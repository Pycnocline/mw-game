//! 一帧的场景通道，顺序固定：
//!
//! 1. 阴影图；
//! 2. 主通道：方块、不透明区块、天空、半透明区块，写进 [`crate::targets::Targets`]；
//! 3. 绘制分辨率上的后处理：高档的光柱（雾、反射这类要读深度的也放这里）；
//! 4. 走时域超分时：运动信息，然后放大；
//! 5. 铺到窗口。高档的场景是线性亮度，由 [`crate::post`] 做泛光、曝光和色调映射再写；
//!    其余档位直接铺。界面由调用方随后叠加，始终是原生分辨率。
//!
//! 标准档和低档在没有缩放和超分时直接画到窗口，没有中间画面。
use crate::geometry::Camera;
use crate::pipeline::depth_attachment;
use crate::stage::Recipe;
use crate::view::{Lens, Step, View, DISTANT};
use crate::{Frame, Renderer};
use glam::Vec2;
use wgpu::*;

mod finish;
mod main_pass;

impl Renderer {
    /// 把场景画到 `target`。界面随后叠加在上面，不经过放大。
    /// 返回要在 `encoder` 之前按顺序提交的命令缓冲。
    pub(crate) fn scene(
        &mut self,
        encoder: &mut CommandEncoder,
        frame: &Frame<'_>,
        target: &TextureView,
    ) -> Vec<CommandBuffer> {
        let mut earlier = Vec::new();
        let step = self.begin_view(frame);
        let lens = self.lens(frame);
        let steady = lens.view_proj();
        let view = View {
            steady,
            raster: step.as_ref().map_or(steady, |s| s.raster),
            eye_proj: step
                .as_ref()
                .map_or_else(|| lens.eye_proj(), |s| s.eye_proj),
            mip_bias: step.as_ref().map_or(0., |_| self.mip_bias()),
            turn: step.as_ref().map_or(0, |s| s.turn),
            rays: lens.rays(step.as_ref().map_or(Vec2::ZERO, |s| s.shift())),
            encoding: self.stage.encoding(),
        };
        self.upload(encoder, frame, &view);
        self.main_pass(encoder, frame, &view, step.is_some(), target);
        // 绘制分辨率上的后处理插在这里，读写 `targets.scene`。
        let wide = step.is_some();
        let delta_ms = self.stage.frame_ms(self.screen.present_mode().is_none());
        let upscaled =
            step.is_some_and(|s| self.upscale(encoder, &mut earlier, &lens, (&s, delta_ms)));
        if let Some(t) = self.screen.timer.as_ref().filter(|_| wide) {
            t.mark(encoder, "upscale");
        }
        self.finish(encoder, target, (upscaled, wide), (delta_ms, lens.far));
        if let Some(t) = &self.screen.timer {
            t.mark(encoder, "post");
        }
        self.draw_peek(encoder, target, lens.far);
        if let Some(v) = &mut self.voxel {
            v.finish_frame();
        }
        earlier
    }

    /// 推进画质切换并备好贴图；走时域超分时返回这一帧的抖动与重投影。
    fn begin_view(&mut self, frame: &Frame<'_>) -> Option<Step> {
        let s = &self.screen;
        let recipe = || Recipe {
            passes: self.pipelines.layouts.clone(),
            voxels: self.voxel.as_ref().map(|v| v.recipe()),
        };
        let offscreen = s.present_mode().is_none();
        let ready = self
            .stage
            .advance(&s.device, &s.queue, &s.upscalers, recipe, offscreen);
        if let (Some(set), Some(v)) = (ready, &mut self.voxel) {
            v.set_wide_pipelines(set);
        }
        if !self.stage.fit(&s.device, &s.queue, s.size) {
            return None;
        }
        let (render, display) = (self.stage.targets.render, self.stage.targets.display);
        let lens = self.lens(frame);
        Some(self.stage.history.step(lens, render, display))
    }

    /// 这一帧的镜头。最高档把远裁剪面推远，加载范围之外的远景也写得进深度。
    fn lens(&self, frame: &Frame<'_>) -> Lens {
        let mut lens = Lens::new(frame, self.screen.size);
        if self.voxel.as_ref().is_some_and(|v| v.caps().deferred) {
            lens.far = DISTANT;
        }
        lens
    }

    /// 低分辨率绘制时按窗口分辨率选贴图层级，细节由多帧累积补齐。
    fn mip_bias(&self) -> f32 {
        let t = &self.stage.targets;
        (t.render[0] as f32 / t.display[0] as f32).log2() - 1.
    }

    /// 写相机、上传会变的实例、需要时重画老场景的阴影图。
    fn upload(&mut self, encoder: &mut CommandEncoder, frame: &Frame<'_>, view: &View) {
        let s = &self.screen;
        // 只在要重画的那一帧换图，新图才会清成全亮。
        if self.revision != Some(frame.revision) {
            let casting = !(frame.landscape.is_empty() && frame.structures.is_empty());
            self.pipelines.fit_shadow(&s.device, casting);
        }
        let p = &self.pipelines;
        let camera = Camera::new(frame, view.eye_proj, view.encoding);
        s.queue
            .write_buffer(&p.camera, 0, bytemuck::bytes_of(&camera));
        if self.revision.is_none() {
            self.landscape.upload(&s.device, &s.queue, frame.landscape);
            let casters: Vec<_> = frame
                .landscape
                .iter()
                .copied()
                .filter(|c| c.glow >= 0. && c.center[1] < 14.)
                .collect();
            self.casters.upload(&s.device, &s.queue, &casters);
        }
        if self.revision != Some(frame.revision) {
            self.structures
                .upload(&s.device, &s.queue, frame.structures);
            self.revision = Some(frame.revision);
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("sunlight"),
                color_attachments: &[],
                depth_stencil_attachment: depth_attachment(&p.shadow, StoreOp::Store),
                ..Default::default()
            });
            pass.set_pipeline(&p.depth);
            pass.set_bind_group(0, &p.global, &[]);
            pass.set_vertex_buffer(0, self.mesh.slice(..));
            self.casters.draw(&mut pass);
            self.structures.draw(&mut pass);
        }
        for (cube, _) in &mut self.avatars {
            cube.center = self.origin.local_dvec3(cube.center.into()).to_array();
        }
        self.moving
            .upload_moving(&s.device, &s.queue, frame.moving, &self.avatars);
        self.avatars.clear();
    }
}

#[cfg(test)]
mod tests;
