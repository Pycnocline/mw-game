//! 界面绘制：把 egui 图形转成网格、上传，再记录成一个叠加通道。

use super::Renderer;
use std::time::{Duration, Instant};
use wgpu::*;

impl Renderer {
    /// 记录界面通道；有生成帧时在它上面用同一份网格再叠一次。返回回调附带的命令缓冲，和网格化、上传、记录三段耗时。
    pub(crate) fn draw_hud(
        &mut self,
        encoder: &mut CommandEncoder,
        (target, extra_target): (&TextureView, Option<&TextureView>),
        ctx: &egui::Context,
        shapes: Vec<egui::epaint::ClippedShape>,
        pixels_per_point: f32,
    ) -> (Vec<CommandBuffer>, [Duration; 3]) {
        let s = &self.screen;
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: s.size,
            pixels_per_point,
        };
        mw_trace::zone!("draw.hud");
        let t0 = Instant::now();
        let redone = self.hud_cache.update(ctx, shapes, pixels_per_point, s.size);
        let t1 = Instant::now();
        mw_trace::past("draw.hud.mesh", t0, t1);
        let paint = &self.hud_cache.paint;
        let extra = if redone {
            self.hud
                .update_buffers(&s.device, &s.queue, encoder, paint, &screen)
        } else {
            Vec::new()
        };
        let t2 = Instant::now();
        mw_trace::past("draw.hud.upload", t1, t2);
        for view in [Some(target), extra_target].into_iter().flatten() {
            let pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("hud"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    depth_slice: None,
                    view,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Load,
                        store: StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            self.hud.render(&mut pass.forget_lifetime(), paint, &screen);
        }
        (extra, [t1 - t0, t2 - t1, t2.elapsed()])
    }
}
