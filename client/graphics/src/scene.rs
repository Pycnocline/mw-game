//! 一帧的场景通道，顺序固定：
//!
//! 1. 阴影图；
//! 2. 主通道：方块、不透明区块、天空、半透明区块，写进 [`crate::targets::Targets`]；
//! 3. 绘制分辨率上的后处理：高档的光柱（雾、反射这类要读深度的也放这里）；
//! 4. 走时域超分时：运动信息，然后放大；
//! 5. 窗口分辨率上的后处理（泛光、曝光、色调映射放这里）；
//! 6. 铺到窗口。界面由调用方随后叠加，始终是原生分辨率。
//!
//! 5 目前是空的，插入位置见 [`Renderer::scene`]。没有缩放和超分时，
//! 场景直接画到窗口，没有中间画面；要加后处理的档位须先放宽
//! [`crate::targets::Targets::new`] 里建 `scene` 的条件。
use crate::geometry::Camera;
use crate::gpu_timer;
use crate::motion::Movers;
use crate::pipeline::{depth_attachment, Output};
use crate::stage::Recipe;
use crate::upscale::Inputs;
use crate::view::{Lens, Step, View, NEAR};
use crate::{Frame, Renderer};
use mw_scene::voxel::sky::DayCycle;
use wgpu::*;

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
        let lens = Lens::new(frame, self.screen.size);
        let steady = lens.view_proj();
        let view = View {
            steady,
            raster: step.as_ref().map_or(steady, |s| s.raster),
            mip_bias: step.as_ref().map_or(0., |_| self.mip_bias()),
        };
        self.upload(encoder, frame, &view);
        self.main_pass(encoder, frame, &view, step.is_some(), target);
        // 绘制分辨率上的后处理插在这里，读写 `targets.scene`。
        let wide = step.is_some();
        let upscaled = step.is_some_and(|s| self.upscale(encoder, &mut earlier, &lens, &s));
        // 窗口分辨率上的后处理插在这里，读 `finished`。
        let t = &self.stage.targets;
        let finished = match &t.temporal {
            Some(images) if upscaled => Some(&images.result),
            _ => t.scene.as_ref(),
        };
        if let Some(image) = finished {
            let device = &self.screen.device;
            self.stage
                .blit
                .draw(device, encoder, &image.view, target, wide);
        }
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
        let lens = Lens::new(frame, s.size);
        Some(self.stage.history.step(lens, render, display))
    }

    /// 低分辨率绘制时按窗口分辨率选贴图层级，细节由多帧累积补齐。
    fn mip_bias(&self) -> f32 {
        let t = &self.stage.targets;
        (t.render[0] as f32 / t.display[0] as f32).log2() - 1.
    }

    /// 写相机、上传会变的实例、需要时重画老场景的阴影图。
    fn upload(&mut self, encoder: &mut CommandEncoder, frame: &Frame<'_>, view: &View) {
        let s = &self.screen;
        let p = &self.pipelines;
        let camera = Camera::new(frame, view.raster, self.stage.passes().srgb);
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
        self.moving
            .upload_moving(&s.device, &s.queue, frame.moving, &self.avatars);
        self.avatars.clear();
    }

    fn main_pass(
        &mut self,
        encoder: &mut CommandEncoder,
        frame: &Frame<'_>,
        view: &View,
        wide: bool,
        target: &TextureView,
    ) {
        let s = &self.screen;
        let p = &self.pipelines;
        let passes = self.stage.passes();
        let images = &self.stage.targets;
        let sky = DayCycle::new(self.time_of_day).state();
        let voxels = self.voxel.as_mut().filter(|v| v.has_chunks()).map(|v| {
            v.use_wide_pipelines(wide);
            v.prepare(&s.device, &s.queue, view, frame.eye, frame.seconds, &sky);
            v.draw_shadow(encoder);
            &*v
        });
        let timer = s.timer.as_ref();
        if let Some(t) = timer {
            t.mark(encoder, gpu_timer::SHADOW_END);
        }
        let shafts = voxels.and_then(|v| v.shaft_source());
        let single = images.scene.as_ref().map_or(target, |i| &i.view);
        let keep = |kept: bool| {
            if kept {
                StoreOp::Store
            } else {
                StoreOp::Discard
            }
        };
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("coast"),
            color_attachments: &[Some(RenderPassColorAttachment {
                depth_slice: None,
                view: images.color.as_ref().unwrap_or(single),
                resolve_target: images.color.as_ref().map(|_| single),
                ops: Operations {
                    load: LoadOp::Clear(Color::BLACK),
                    store: keep(images.color.is_none()),
                },
            })],
            // 运动通道和光柱要读深度，其余时候不写回显存。
            depth_stencil_attachment: depth_attachment(
                &images.depth.view,
                keep(wide || shafts.is_some()),
            ),
            ..Default::default()
        });
        // 区块渲染器自己在不透明之后画天空。
        if voxels.is_none() {
            pass.set_pipeline(&passes.sky);
            pass.set_bind_group(0, &p.global, &[]);
            pass.draw(0..3, 0..1);
        }
        pass.set_pipeline(&passes.terrain);
        pass.set_bind_group(0, &p.global, &[]);
        pass.set_bind_group(1, &p.sampling, &[]);
        pass.set_vertex_buffer(0, self.mesh.slice(..));
        self.structures.draw(&mut pass);
        self.moving.draw(&mut pass);
        match voxels {
            Some(v) => v.draw(&mut pass, timer),
            None => {
                self.landscape.draw(&mut pass);
                if let Some(t) = timer {
                    t.mark_empty_pass(&mut pass);
                }
            }
        }
        drop(pass);
        if let Some(source) = shafts {
            let at = crate::shafts::Frame {
                depth: &images.depth.view,
                color: single,
                output: Output {
                    samples: images.depth.texture.sample_count(),
                    ..self.stage.output()
                },
                size: images.render,
            };
            self.shafts.record(&s.device, encoder, source, at);
        }
        if let Some(t) = timer {
            t.mark(encoder, gpu_timer::SHAFTS_END);
        }
    }

    /// 写运动信息并放大。返回结果是否可用；不可用时这一帧直接拉伸，之后改用普通放大。
    fn upscale(
        &mut self,
        encoder: &mut CommandEncoder,
        earlier: &mut Vec<CommandBuffer>,
        lens: &Lens,
        step: &Step,
    ) -> bool {
        let s = &self.screen;
        let delta_ms = self.stage.frame_ms();
        let sharpness = self.stage.quality().sharpness;
        let Some((kit, t)) = self.stage.kit() else {
            return false;
        };
        let (Some(images), Some(scene)) = (&t.temporal, &t.scene) else {
            return false;
        };
        let movers = Movers {
            mesh: &self.mesh,
            cubes: &self.moving,
            voxels: self.voxel.as_ref().filter(|v| v.has_chunks()),
        };
        kit.motion.record(
            &s.device,
            &s.queue,
            encoder,
            (&t.depth.view, images),
            &step.reprojection,
            &movers,
        );
        let inputs = Inputs {
            color: &scene.texture,
            depth: &t.depth.texture,
            motion: &images.motion.texture,
            reactive: &images.reactive.texture,
            result: &images.result.texture,
            jitter: step.jitter.to_array(),
            near: NEAR,
            far: lens.far,
            fovy: lens.fovy,
            delta_ms,
            sharpness,
            reset: step.reset,
        };
        match kit.upscaler.record(encoder, &inputs) {
            Ok(None) => true,
            Ok(Some(own)) => {
                // 已录的部分先收尾，后面的内容录进新的编码器。
                let rest = s.device.create_command_encoder(&Default::default());
                earlier.push(std::mem::replace(encoder, rest).finish());
                earlier.push(own);
                true
            }
            Err(why) => {
                self.stage.fail(why);
                false
            }
        }
    }
}

#[cfg(test)]
mod tests;
