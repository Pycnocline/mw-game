//! 最高档的水面通道：画水之前把颜色和深度各复制一份，水读着它们算折射、吸收和倒影，
//! 合成好再写回去，并写下水面自己的深度。着色器在 `shaders/top/water.wgsl`。
//!
//! 玻璃画两遍：水之前画全部，折射里才看得到水下的玻璃；水之后只补画挡在水前面的。
use super::batch;
use super::layers::LayerTable;
use super::VoxelRenderer;
use crate::gpu_timer::GpuTimer;
use crate::pipeline::Output;
use crate::targets;
use mw_scene::voxel::vertex::flags;
use mw_scene::voxel::MeshPart;
use pipelines::WaterPipelines;
use waves::Waves;
use wgpu::*;

pub(super) mod pipelines;
mod waves;

/// 画水之前的颜色和深度。
struct Behind {
    color: Texture,
    depth: Texture,
}

impl Behind {
    fn new(device: &Device, color: &Texture, depth: &Texture) -> Self {
        let like = |label, of: &Texture| {
            let output = Output {
                format: of.format(),
                samples: 1,
            };
            let usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
            targets::texture(device, label, [of.width(), of.height()], output, usage)
        };
        Self {
            color: like("behind water", color),
            depth: like("depth behind water", depth),
        }
    }

    fn fits(&self, color: &Texture) -> bool {
        self.color.size() == color.size() && self.color.format() == color.format()
    }

    fn copy(&self, encoder: &mut CommandEncoder, color: &Texture, depth: &Texture) {
        for (from, to) in [(color, &self.color), (depth, &self.depth)] {
            encoder.copy_texture_to_texture(from.as_image_copy(), to.as_image_copy(), from.size());
        }
    }
}

/// 见过的液体各用哪一层贴图。水的侧面没有标志，靠贴图认出来。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Liquids([u32; 4]);

impl Default for Liquids {
    fn default() -> Self {
        Self([u32::MAX; 4])
    }
}

impl Liquids {
    /// 记下这块网格里液面用的贴图。超过四种的不记，它们的侧面照玻璃画。
    pub fn learn(&mut self, part: &MeshPart, layers: &LayerTable) {
        let tops = part
            .vertices
            .iter()
            .filter(|v| v.flags & flags::LIQUID != 0 && v.flags & flags::EMISSIVE == 0);
        for v in tops {
            let layer = u32::from(layers.layer(v.tile));
            if !self.0.contains(&layer) {
                if let Some(free) = self.0.iter_mut().find(|l| **l == u32::MAX) {
                    *free = layer;
                }
            }
        }
    }
}

/// 水面留在渲染器里的状态。
#[derive(Default)]
pub(super) struct Wet {
    /// 画面里有半透明方块时才建，换着色器包时放掉。
    pub live: Option<Water>,
    pub liquids: Liquids,
}

/// 水面通道的长期资源。
pub(super) struct Water {
    waves: Waves,
    behind: Behind,
    /// 绑定组依赖的原点缓冲和场景深度，换新时重建。
    origins: Buffer,
    depth: Texture,
    /// 画水时、补画玻璃时各用一组；画水时不能读正在写的深度。
    groups: [BindGroup; 2],
}

impl VoxelRenderer {
    /// 备好贴图并合成这一帧的波形。`color`、`depth` 是场景的颜色和深度。
    pub(crate) fn prepare_water(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        [color, depth]: [&Texture; 2],
        seconds: f32,
    ) {
        if self.selection.translucent.cmds.is_empty() {
            return;
        }
        let origins = self.origins.buffer();
        let kept = self.water.live.take();
        let water = match kept {
            Some(w) if w.behind.fits(color) && w.origins == *origins && w.depth == *depth => w,
            old => {
                let (waves, behind) = match old {
                    Some(w) => (w.waves, Some(w.behind)),
                    None => (Waves::new(device, &self.queue), None),
                };
                let behind = behind
                    .filter(|b| b.fits(color))
                    .unwrap_or_else(|| Behind::new(device, color, depth));
                let groups = self.water_groups(device, &waves, &behind, depth);
                Water {
                    waves,
                    behind,
                    origins: origins.clone(),
                    depth: depth.clone(),
                    groups,
                }
            }
        };
        water
            .waves
            .update(&self.queue, encoder, seconds, self.water.liquids.0);
        self.water.live = Some(water);
    }

    fn water_groups(
        &self,
        device: &Device,
        waves: &Waves,
        behind: &Behind,
        depth: &Texture,
    ) -> [BindGroup; 2] {
        let [color, below, after] =
            [&behind.color, &behind.depth, depth].map(|t| t.create_view(&Default::default()));
        [&below, &after].map(|last| {
            let resources = [
                self.origins.buffer().as_entire_binding(),
                BindingResource::TextureView(&color),
                BindingResource::TextureView(&below),
                BindingResource::TextureView(&waves.view),
                BindingResource::Sampler(&waves.sampler),
                waves.table.as_entire_binding(),
                BindingResource::TextureView(last),
            ];
            let entries: Vec<_> = (0..)
                .zip(resources)
                .map(|(binding, resource)| BindGroupEntry { binding, resource })
                .collect();
            device.create_bind_group(&BindGroupDescriptor {
                label: Some("water"),
                layout: &self.layouts.water,
                entries: &entries,
            })
        })
    }

    fn draw_translucent(
        &self,
        pass: &mut RenderPass<'_>,
        pipeline: &RenderPipeline,
        group: &BindGroup,
    ) {
        self.bind(pass, pipeline);
        pass.set_bind_group(2, group, &[]);
        batch::record_plan(
            pass,
            &self.translucent_arena,
            &self.selection.translucent,
            self.indirect.as_ref().map(|args| args.translucent.buffer()),
        );
    }

    /// 这一帧画水要的东西；没有半透明方块时为 `None`。
    fn wet(&self) -> Option<(&Water, &WaterPipelines)> {
        let any = !self.selection.translucent.cmds.is_empty();
        let ready = self.water.live.as_ref().zip(self.active().water.as_ref());
        ready.filter(|_| any)
    }

    /// 天空，以及水面之前的那遍玻璃。画在带天空查询的通道里。
    pub(crate) fn draw_sky_and_glass(&self, pass: &mut RenderPass<'_>, timer: Option<&GpuTimer>) {
        if let Some(t) = timer {
            t.open(pass);
        }
        self.sky_probe.around(pass, |pass| self.draw_sky(pass));
        if let Some(t) = timer {
            t.mark_pass(pass, "sky");
        }
        if let Some((water, p)) = self.wet() {
            if let Some(t) = timer {
                t.open(pass);
            }
            self.draw_translucent(pass, &p.first, &water.groups[0]);
            if let Some(t) = timer {
                t.mark_pass(pass, "glass");
            }
        }
    }

    /// 水面、水前面的玻璃和雨。`color`、`depth` 是场景的颜色和深度。
    pub(crate) fn draw_water(
        &self,
        encoder: &mut CommandEncoder,
        [color, depth]: [&Texture; 2],
        timer: Option<&GpuTimer>,
    ) {
        let [color_view, depth_view] = [color, depth].map(|t| t.create_view(&Default::default()));
        let light = self.geometry.as_ref().map(|g| &g.layers[pipelines::LIGHT]);
        let begin =
            |encoder: &mut CommandEncoder, write: bool, draw: &dyn Fn(&mut RenderPass<'_>)| {
                let views = [Some(&color_view), light.filter(|_| write)];
                let attachments = views.map(|view| {
                    view.map(|view| RenderPassColorAttachment {
                        depth_slice: None,
                        view,
                        resolve_target: None,
                        ops: Operations {
                            load: LoadOp::Load,
                            store: StoreOp::Store,
                        },
                    })
                });
                let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                    label: Some("water"),
                    color_attachments: if write {
                        &attachments
                    } else {
                        &attachments[..1]
                    },
                    depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                        view: &depth_view,
                        depth_ops: write.then_some(Operations {
                            load: LoadOp::Load,
                            store: StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    ..Default::default()
                });
                if let Some(t) = timer {
                    t.open(&mut pass);
                }
                draw(&mut pass);
                if let Some(t) = timer {
                    t.close(&mut pass);
                }
            };
        let wet = self.wet();
        if let Some((water, p)) = wet {
            water.behind.copy(encoder, color, depth);
            begin(encoder, true, &|pass| {
                self.draw_translucent(pass, &p.surface, &water.groups[0]);
            });
            if let Some(t) = timer {
                t.mark(encoder, "water");
            }
        }
        begin(encoder, false, &|pass| {
            if let Some((water, p)) = wet {
                self.draw_translucent(pass, &p.last, &water.groups[1]);
            }
            self.draw_rain(pass);
        });
        if let Some(t) = timer {
            t.mark(encoder, "translucent");
        }
    }
}
