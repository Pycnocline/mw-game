//! 主通道。装了剔除器时拆成两个渲染通道，中间让它读第一遍的深度；否则只有一个。
mod begin;
mod fixed;

use crate::effect::{FrameInputs, MirrorView, SceneInputs};
use crate::geometry::Lit;
use crate::pipeline::Output;
use crate::view::View;
use crate::voxel::cull::CullDepth;
use crate::voxel::VoxelRenderer;
use crate::{Frame, Renderer};
use begin::begin_scene;
use bytemuck::bytes_of;
use fixed::Fixed;
use mw_scene::voxel::sky::DayCycle;
use wgpu::*;

/// 附加通道能画的水中倒影。镜头在水里时倒影朝下看，附加通道不画。
fn mirror_views(v: &VoxelRenderer) -> Vec<MirrorView> {
    v.planar_views()
        .filter(|(_, at)| at.eye.y < at.cut)
        .map(|(index, at)| MirrorView {
            index,
            eye_proj: at.eye_proj,
            eye: at.eye,
            surface: at.cut,
            size: at.size,
        })
        .collect()
}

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
        let far_sea = self.effects.iter().find_map(|(_, e)| e.far_sea());
        let eye = frame.eye.as_vec3();
        let voxels = self.voxel.as_mut().filter(|v| v.has_chunks()).map(|v| {
            v.use_wide_pipelines(wide);
            v.set_far_sea(far_sea);
            v.prepare(&s.device, &s.queue, view, eye, frame.seconds, &sky);
            v.paint_heavens(&s.device, encoder);
            if let Some(day) = v.daylight() {
                let lit = Lit::by_day(day);
                s.queue
                    .write_buffer(&self.pipelines.camera, Lit::OFFSET, bytes_of(&lit));
            }
            v.draw_shadow(encoder, s.timer.as_ref());
            v.draw_lamps(encoder, eye, s.timer.as_ref());
            v.fit_clouds(&s.device, images.render);
            let late = v.caps().deferred;
            if !late {
                v.draw_clouds(encoder);
            }
            v.draw_shade(encoder);
            v.draw_mirror(encoder);
            if let Some(t) = &s.timer {
                t.mark(encoder, if late { "shade" } else { "clouds" });
            }
            if v.caps().deferred {
                v.fit_geometry(&s.device, images.render, &images.depth.texture);
                if let Some(scene) = &images.scene {
                    let read = [&scene.texture, &images.depth.texture];
                    v.prepare_clear(&s.device, read);
                    v.water_grid(self.grid.as_ref());
                    v.prepare_water(&s.device, encoder, read, view, eye);
                    if let Some(t) = &s.timer {
                        t.mark(encoder, "waves");
                    }
                }
            }
            v.prepare_rain(&s.device, self.stage.output(), wide);
            v.prepare_energy(&s.device, self.stage.output());
            v.prepare_plumes(&s.device, self.stage.output());
            v.prepare_particles(&s.device, self.stage.output(), wide);
            v.prepare_crack(&s.device, self.stage.output());
            &*v
        });
        let timer = s.timer.as_ref();
        let inputs = FrameInputs {
            format: self.stage.output().format,
            linear: self.stage.linear(),
            samples: images.depth.texture.sample_count(),
            size: images.render,
            eye_proj: view.eye_proj,
            eye,
            origin: self.origin.blocks(),
            sun: sky.sun_dir.into(),
            daylight: sky.daylight,
        };
        if let Some(grid) = &mut self.grid {
            let history = self.stage.method().is_some();
            grid.write_tracing(&s.queue, self.tracing, history);
        }
        for (name, effect) in &mut self.effects {
            effect.prepare(&s.device, &s.queue, encoder, &inputs);
            if let Some(t) = timer {
                t.mark(encoder, name);
            }
        }
        if let Some(v) = voxels {
            self.monitors
                .prepare(&s.device, &s.queue, encoder, v, &inputs);
        }
        let shafts = voxels.and_then(|v| v.shaft_source());
        let single = images.scene.as_ref().map_or(target, |i| &i.view);
        let deferred = voxels.filter(|v| v.caps().deferred);
        let keep_depth = wide
            || deferred.is_some()
            || shafts.is_some()
            || !self.effects.is_empty()
            || self.peek.on();
        let mut culled = voxels.zip(self.culler.as_mut()).and_then(|(v, culler)| {
            let input = v.cull_frame(view.eye_proj, eye)?;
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
            v.draw_clouds(encoder);
            if let Some(t) = timer {
                t.mark(encoder, "clouds");
            }
            if let Some(geometry) = v.geometry_inputs(inputs, depth, self.grid.as_ref()) {
                for (name, effect) in &mut self.effects {
                    effect.light(&s.device, &s.queue, encoder, &geometry);
                    if let Some(t) = timer {
                        t.mark(encoder, name);
                    }
                }
            }
            let indirect = self.effects.iter().find_map(|(_, e)| e.indirect());
            v.draw_light(
                &s.device,
                (indirect, self.grid.as_ref()),
                encoder,
                single,
                depth,
            );
            if let Some(t) = timer {
                t.mark(encoder, "light");
            }
            fixed.aim(&s.queue, v, frame.seconds);
            let views = mirror_views(v);
            let mut more = fixed.any();
            for (_, effect) in &mut self.effects {
                // 没有倒影也要说一声，不然会留着上一次的。
                more |= effect.mirror(&s.device, &s.queue, &views);
            }
            let effects = &self.effects;
            let extra = |pass: &mut RenderPass<'_>, k: usize| {
                fixed.mirrored(pass, k);
                for (_, effect) in effects {
                    effect.draw_mirrored(pass, k);
                }
            };
            v.draw_planar(encoder, timer, more.then_some(&extra));
        }
        let effects = &self.effects;
        let far = |pass: &mut RenderPass<'_>| {
            self.monitors.draw(pass);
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
            v.draw_heavens(&mut pass, timer);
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
            let scene = images.scene.as_ref();
            if !scene.is_some_and(|i| v.draw_sunk(encoder, &i.texture)) {
                v.draw_mist(&s.device, self.grid.as_ref(), encoder, single);
            }
        }
        if let (Some(t), true) = (timer, deferred.is_some()) {
            t.mark(encoder, "air");
        }
        for (name, effect) in &mut self.effects {
            let inputs = SceneInputs {
                frame: inputs,
                color: single,
                depth: &images.depth.view,
                grid: self.grid.as_ref(),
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
