//! 最高档的水面通道：画水之前把颜色和深度各复制一份，水读着它们算折射、吸收和倒影，
//! 合成好再写回去，并写下水面自己的深度。着色器在 `shaders/top/water.wgsl`。
//!
//! 冰和玻璃分两次画，水后面的在水之前，水前面的在水之后，见 `clear.rs`。
use super::batch;
use super::clear::Side;
use super::effects::Effects;
use super::sky_probe::SkyProbe;
use super::VoxelRenderer;
use crate::effect::FarSea;
use crate::gpu_timer::GpuTimer;
use crate::view::View;
use glam::Vec3;
use groups::here;
pub(super) use liquids::Liquids;
use mw_scene::voxel::submerged::Submerged;
use pipelines::WaterPipelines;
use planar::Planar;
use rest::Rest;
use waves::Waves;
use wgpu::*;

mod caustics;
mod cells;
mod far;
mod groups;
mod images;
mod levels;
mod liquids;
mod looking;
pub(super) mod pipelines;
mod planar;
mod rest;
mod seas;
mod shift;
mod starts;
mod sunk;
mod turned;
mod waves;

/// 画水之前的颜色和深度。
pub(super) struct Behind {
    pub color: Texture,
    pub depth: Texture,
}

impl Behind {
    /// `levels` 是颜色那张一共几级，只有第 0 级由 [`Self::copy`] 填。
    pub fn new(device: &Device, color: &Texture, depth: &Texture, levels: u32) -> Self {
        let like = |label, of: &Texture, levels| {
            let largest = of.size().max_mips(TextureDimension::D2);
            device.create_texture(&TextureDescriptor {
                label: Some(label),
                size: of.size(),
                mip_level_count: largest.min(levels),
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: of.format(),
                usage: TextureUsages::TEXTURE_BINDING
                    | TextureUsages::COPY_DST
                    | TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
        };
        Self {
            color: like("behind water", color, levels),
            depth: like("depth behind water", depth, 1),
        }
    }

    pub fn fits(&self, color: &Texture) -> bool {
        self.color.size() == color.size() && self.color.format() == color.format()
    }

    pub fn copy(&self, encoder: &mut CommandEncoder, color: &Texture, depth: &Texture) {
        for (from, to) in [(color, &self.color), (depth, &self.depth)] {
            encoder.copy_texture_to_texture(from.as_image_copy(), to.as_image_copy(), from.size());
        }
    }
}

/// 水面留在渲染器里的状态。
#[derive(Default)]
pub(super) struct Wet {
    /// 视野里有水时才建，换着色器包时放掉。
    pub live: Option<Water>,
    pub liquids: Liquids,
    cells: cells::Cells,
    pub levels: levels::Levels,
    /// 远景通道留给水面来画的海。
    pub far: Option<FarSea>,
    /// 调用方说镜头在水里。
    pub over: Option<Submerged>,
    /// 镜头头顶的水，见 `planar::Block::sunk`；不在水里为 `None`。
    pub sunk: Option<[f32; 4]>,
    /// 镜头浸在熔岩里，触发橙红短距雾。
    pub in_lava: bool,
}

/// 水面通道的长期资源。
pub(super) struct Water {
    waves: Waves,
    rest: Rest,
    behind: Behind,
    planar: Planar,
    /// 前几帧水面有没有露出来，一直没有就不画倒影。
    probe: SkyProbe,
    /// 绑定组依赖的原点缓冲和场景深度，换新时重建。
    origins: Buffer,
    depth: Texture,
    cells: cells::Cells,
    /// 画水时、水下的全屏通道各用一组；画水时不能读正在写的深度。
    groups: [BindGroup; 2],
}

impl VoxelRenderer {
    /// 备好贴图并合成这一帧的波形。`color`、`depth` 是场景的颜色和深度。
    pub(crate) fn prepare_water(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        [color, depth]: [&Texture; 2],
        view: &View,
        eye: Vec3,
    ) {
        self.find_surface(eye);
        if !self.any_water() {
            if let Some(water) = &mut self.water.live {
                water.rest.leave();
            }
            return;
        }
        let seconds = self.globals_now.eye_time[3];
        let kept = self.water.live.take();
        let mut water = match kept {
            Some(w) if w.fits(self, color, depth) => w,
            old => {
                let (waves, sized) = match old {
                    Some(w) => (w.waves, Some((w.behind, w.planar, w.probe))),
                    None => (Waves::new(device, &self.queue), None),
                };
                let (behind, planar, probe) =
                    sized.filter(|(b, ..)| b.fits(color)).unwrap_or_else(|| {
                        let behind = Behind::new(device, color, depth, 1);
                        (behind, Planar::new(self, device), SkyProbe::new(device))
                    });
                let groups =
                    self.water_groups(device, (&waves, &behind, &planar), depth, here(self));
                self.spaces.all.values_mut().for_each(|s| s.water = None);
                Water {
                    waves,
                    rest: Rest::new(),
                    behind,
                    planar,
                    probe,
                    origins: self.origins.buffer().clone(),
                    depth: depth.clone(),
                    cells: self.water.cells.clone(),
                    groups,
                }
            }
        };
        let covered = water.probe.begin_frame(device);
        // 探针只看得到区块里的水面，远海和镜头在水里时照常更新。
        let idle = covered && self.water.sunk.is_none() && self.water.far.is_none();
        water
            .waves
            .aim(&self.queue, self.origin, self.water.liquids.0);
        if water.rest.due(idle) {
            water.waves.update(&self.queue, encoder, seconds);
        }
        // 关掉水面效果时着色器不用倒影，也就不画。
        let hidden = covered || !self.effects.has(Effects::WATER);
        let planar = &mut water.planar;
        if planar.prepare(self, device, color, (view, eye), hidden) {
            let maps = (&water.waves, &water.behind, &water.planar);
            water.groups = self.water_groups(device, maps, depth, here(self));
            self.spaces.all.values_mut().for_each(|s| s.water = None);
        }
        self.fill_space_groups(device, &water, depth);
        self.water.live = Some(water);
    }

    fn draw_surface(&self, pass: &mut RenderPass<'_>, pipeline: &RenderPipeline, water: &Water) {
        self.bind(pass, pipeline);
        pass.set_bind_group(2, &water.groups[0], &[]);
        batch::record_plan(
            pass,
            &self.translucent_arena,
            &self.selection.translucent,
            self.indirect.as_ref().map(|args| args.translucent.buffer()),
        );
        self.record_wet_spaces(pass);
    }

    /// 视野里有没有水，被挡住的也算。只有冰和玻璃时不必为水面做准备。
    fn any_water(&self) -> bool {
        self.water.sunk.is_some() || self.water.far.is_some() || self.sheets().wet
    }

    /// 这一帧画水要的东西；视野里没有水时为 `None`。
    fn wet(&self) -> Option<(&Water, &WaterPipelines)> {
        let any = self.any_water();
        let ready = self.water.live.as_ref().zip(self.active().water.as_ref());
        ready.filter(|_| any)
    }

    /// 天空，画在带天空查询的通道里。
    pub(crate) fn draw_heavens(&self, pass: &mut RenderPass<'_>, timer: Option<&GpuTimer>) {
        if let Some(t) = timer {
            t.open(pass);
        }
        self.sky_probe.around(pass, |pass| self.draw_sky(pass));
        if let Some(t) = timer {
            t.mark_pass(pass, "sky");
        }
        self.draw_crack(pass);
    }

    /// 水面和它前后的冰与玻璃、能量光束和雨。`color`、`depth` 是场景的颜色和深度。
    pub(crate) fn draw_water(
        &self,
        encoder: &mut CommandEncoder,
        [color, depth]: [&Texture; 2],
        timer: Option<&GpuTimer>,
    ) {
        let [color_view, depth_view] = [color, depth].map(|t| t.create_view(&Default::default()));
        let light = self.geometry.as_ref().map(|g| &g.layers[pipelines::LIGHT]);
        let wet = self.wet();
        let queries = wet.and_then(|(water, _)| water.probe.set());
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
                    occlusion_query_set: queries.filter(|_| write),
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
        self.draw_clear(encoder, [color, depth], Side::BehindWater, timer);
        if let Some((water, p)) = wet {
            water.behind.copy(encoder, color, depth);
            begin(encoder, true, &|pass| {
                water.probe.around(pass, |pass| {
                    self.draw_surface(pass, &p.surface, water);
                });
                self.draw_far_sea(pass, &p.far, water);
            });
            water.probe.resolve(encoder);
            if let Some(t) = timer {
                t.mark(encoder, "water");
            }
        }
        if self.sheets().wet || self.water.far.is_some() {
            self.draw_clear(encoder, [color, depth], Side::BeforeWater, timer);
        }
        begin(encoder, false, &|pass| {
            self.draw_plumes(pass);
            self.draw_energy(pass);
            self.draw_rain(pass);
        });
        // 光束、水汽和雨要按冰后面的深度画，冰的深度最后才写。
        self.settle_clear(encoder, depth);
        if let Some(t) = timer {
            t.mark(encoder, "translucent");
        }
    }
}
