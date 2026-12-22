//! 主通道。装了剔除器时拆成两个渲染通道，中间让它读第一遍的深度；否则只有一个。
use crate::effect::{FrameInputs, SceneInputs};
use crate::geometry::{Batch, Lit};
use crate::pipeline::{depth_attachment, Output, PassSet, Passes};
use crate::targets::Targets;
use crate::view::View;
use crate::voxel::cull::CullDepth;
use crate::{Frame, Renderer};
use bytemuck::bytes_of;
use mw_scene::voxel::sky::DayCycle;
use wgpu::*;

impl Renderer {
    pub(super) fn main_pass(
        &mut self,
        encoder: &mut CommandEncoder,
        frame: &Frame<'_>,
        view: &View,
        wide: bool,
        target: &TextureView,
    ) {
        let s = &self.screen;
        let fixed = Fixed {
            passes: &self.pipelines,
            scene: self.stage.passes(),
            mesh: &self.mesh,
            structures: &self.structures,
            moving: &self.moving,
        };
        let images = &self.stage.targets;
        let sky = DayCycle::new(self.time_of_day).state();
        let voxels = self.voxel.as_mut().filter(|v| v.has_chunks()).map(|v| {
            v.use_wide_pipelines(wide);
            v.prepare(&s.device, &s.queue, view, frame.eye, frame.seconds, &sky);
            v.paint_heavens(&s.device, encoder);
            if let Some(day) = v.daylight() {
                let lit = Lit::by_day(day);
                s.queue
                    .write_buffer(&self.pipelines.camera, Lit::OFFSET, bytes_of(&lit));
            }
            v.draw_shadow(encoder, s.timer.as_ref());
            v.draw_lamps(encoder, frame.eye, s.timer.as_ref());
            v.draw_clouds(&s.device, encoder, images.render);
            v.draw_shade(encoder);
            v.draw_mirror(encoder);
            if let Some(t) = &s.timer {
                t.mark(encoder, "clouds");
            }
            if v.caps().deferred {
                v.fit_geometry(&s.device, images.render, &images.depth.texture);
                if let Some(scene) = &images.scene {
                    let read = [&scene.texture, &images.depth.texture];
                    v.prepare_water(&s.device, encoder, read, frame.seconds);
                    if let Some(t) = &s.timer {
                        t.mark(encoder, "waves");
                    }
                }
            }
            v.prepare_rain(&s.device, self.stage.output(), wide);
            &*v
        });
        let timer = s.timer.as_ref();
        let inputs = FrameInputs {
            format: self.stage.output().format,
            linear: self.stage.linear(),
            samples: images.depth.texture.sample_count(),
            size: images.render,
            view_proj: view.raster,
            eye: frame.eye,
            sun: sky.sun_dir.into(),
            daylight: sky.daylight,
        };
        for (name, effect) in &mut self.effects {
            effect.prepare(&s.device, &s.queue, encoder, &inputs);
            if let Some(t) = timer {
                t.mark(encoder, name);
            }
        }
        let shafts = voxels.and_then(|v| v.shaft_source());
        let single = images.scene.as_ref().map_or(target, |i| &i.view);
        let deferred = voxels.filter(|v| v.caps().deferred);
        let keep_depth = wide || deferred.is_some() || shafts.is_some() || !self.effects.is_empty();
        let mut culled = voxels.zip(self.culler.as_mut()).and_then(|(v, culler)| {
            let input = v.cull_frame(view.raster, frame.eye)?;
            let first = culler.first(&s.device, &s.queue, encoder, &input);
            Some((v, culler, input, first))
        });
        // 天空只画在带着查询集的通道里。
        let queries = voxels.and_then(|v| v.sky_queries());
        let cull_depth = CullDepth {
            view: &images.depth.view,
            size: images.render,
            samples: images.depth.texture.sample_count(),
        };
        if let Some(v) = deferred {
            // 画两遍的剔除和直接画一样，只是画进几何贴图。
            let depth = &images.depth.view;
            if let Some((v, culler, input, first)) = &mut culled {
                v.draw_solid(encoder, depth, true, Some(first), false, timer);
                let second = culler.second(&s.device, &s.queue, encoder, input, &cull_depth);
                v.draw_solid(encoder, depth, false, Some(&second), true, timer);
            } else {
                v.draw_solid(encoder, depth, true, v.opaque_args(), true, timer);
            }
            if let Some(t) = timer {
                t.mark(encoder, "opaque");
            }
            if let Some(geometry) = v.geometry_inputs(inputs, depth) {
                for (name, effect) in &mut self.effects {
                    effect.light(&s.device, &s.queue, encoder, &geometry);
                    if let Some(t) = timer {
                        t.mark(encoder, name);
                    }
                }
            }
            let indirect = self.effects.iter().find_map(|(_, e)| e.indirect());
            v.draw_light(&s.device, indirect, encoder, single, depth);
            if let Some(t) = timer {
                t.mark(encoder, "light");
            }
        }
        let effects = &self.effects;
        let far = |pass: &mut RenderPass<'_>| {
            for (name, effect) in effects {
                effect.draw(pass);
                if let Some(t) = timer {
                    t.mark_pass(pass, name);
                }
            }
        };
        let mut pass = match culled {
            _ if deferred.is_some() => {
                let mut pass =
                    begin_scene(images, encoder, single, false, true, keep_depth, queries);
                fixed.draw(&mut pass, false);
                if let Some(t) = timer {
                    t.mark_pass(&mut pass, "opaque");
                }
                far(&mut pass);
                pass
            }
            None => {
                let mut pass =
                    begin_scene(images, encoder, single, true, true, keep_depth, queries);
                if let Some(t) = timer {
                    t.open(&mut pass);
                }
                fixed.draw(&mut pass, voxels.is_none());
                if let Some(v) = voxels {
                    v.draw(&mut pass, timer, far);
                }
                pass
            }
            Some((v, culler, input, first)) => {
                let mut pass = begin_scene(images, encoder, single, true, false, true, queries);
                if let Some(t) = timer {
                    t.open(&mut pass);
                }
                fixed.draw(&mut pass, false);
                v.draw_opaque(&mut pass, Some(&first));
                if let Some(t) = timer {
                    t.close(&mut pass);
                }
                drop(pass);
                let second = culler.second(&s.device, &s.queue, encoder, &input, &cull_depth);
                let mut pass =
                    begin_scene(images, encoder, single, false, true, keep_depth, queries);
                if let Some(t) = timer {
                    t.open(&mut pass);
                }
                v.draw_opaque(&mut pass, Some(&second));
                v.draw_rest(&mut pass, timer, far);
                pass
            }
        };
        if let Some(v) = deferred {
            v.draw_sky_and_glass(&mut pass, timer);
        }
        if voxels.is_none() {
            self.landscape.draw(&mut pass);
            if let Some(t) = timer {
                t.mark_pass(&mut pass, "opaque");
            }
        }
        drop(pass);
        if let Some((v, scene)) = deferred.zip(images.scene.as_ref()) {
            v.draw_water(encoder, [&scene.texture, &images.depth.texture], timer);
        }
        if let Some(v) = voxels {
            v.resolve_sky(encoder);
        }
        if let Some(v) = deferred {
            v.draw_mist(encoder, single);
        }
        if let (Some(t), true) = (timer, deferred.is_some()) {
            t.mark(encoder, "air");
        }
        for (name, effect) in &mut self.effects {
            let inputs = SceneInputs {
                frame: inputs,
                color: single,
                depth: &images.depth.view,
            };
            effect.record(&s.device, &s.queue, encoder, &inputs);
            if let Some(t) = timer {
                t.mark(encoder, name);
            }
        }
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
            if let Some(t) = timer {
                t.mark(encoder, "shafts");
            }
        }
    }
}

/// 开一个场景渲染通道。`clear`：清屏还是接着画；`last`：是否最后一个（合并多重采样）。
fn begin_scene<'e>(
    images: &Targets,
    encoder: &'e mut CommandEncoder,
    single: &TextureView,
    clear: bool,
    last: bool,
    keep_depth: bool,
    queries: Option<&'e QuerySet>,
) -> RenderPass<'e> {
    let keep = |kept: bool| {
        if kept {
            StoreOp::Store
        } else {
            StoreOp::Discard
        }
    };
    // 运动通道和光柱要读深度，其余时候不写回显存。
    let mut depth = depth_attachment(&images.depth.view, keep(keep_depth));
    if let Some(ops) = depth.as_mut().and_then(|d| d.depth_ops.as_mut()) {
        if !clear {
            ops.load = LoadOp::Load;
        }
    }
    encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("coast"),
        color_attachments: &[Some(RenderPassColorAttachment {
            depth_slice: None,
            view: images.color.as_ref().unwrap_or(single),
            resolve_target: images.color.as_ref().filter(|_| last).map(|_| single),
            ops: Operations {
                load: if clear {
                    LoadOp::Clear(Color::BLACK)
                } else {
                    LoadOp::Load
                },
                store: keep(!last || images.color.is_none()),
            },
        })],
        depth_stencil_attachment: depth,
        occlusion_query_set: queries,
        ..Default::default()
    })
}

/// 区块之前画的部分用到的东西。
struct Fixed<'a> {
    passes: &'a Passes,
    scene: &'a PassSet,
    mesh: &'a Buffer,
    structures: &'a Batch,
    moving: &'a Batch,
}

impl Fixed<'_> {
    /// 没有区块时的天空、固定结构和移动物体。
    fn draw(&self, pass: &mut RenderPass<'_>, sky: bool) {
        let (p, passes) = (self.passes, self.scene);
        // 区块渲染器自己在不透明之后画天空。
        if sky {
            pass.set_pipeline(&passes.sky);
            pass.set_bind_group(0, &p.global, &[]);
            pass.draw(0..3, 0..1);
        }
        pass.set_pipeline(&passes.terrain);
        pass.set_bind_group(0, &p.global, &[]);
        pass.set_bind_group(1, &p.sampling, &[]);
        pass.set_vertex_buffer(0, self.mesh.slice(..));
        self.structures.draw(pass);
        self.moving.draw(pass);
    }
}
