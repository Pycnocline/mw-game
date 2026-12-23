//! 最高档的冰和玻璃：看得进去、越厚颜色越深，光在里面散开、拐弯，表面反光。
//! 着色器在 `shaders/top/clear.wgsl` 和 `clear_*.wgsl`。
//!
//! 水把画面分成前后两段，冰和玻璃也分两次画：水后面的先画，水的折射里才看得到；水画完再画
//! 水前面的。每次先把背后的颜色和深度复制一份来读。复制出来的是自己的一份，不能和水共用：
//! 水下的通道要读画水之前的那份。画面里没有冰和玻璃时这里一步都不做。
use super::chunk_table::Sheets;
use super::water::Behind;
use super::{batch, VoxelRenderer};
use crate::gpu_timer::GpuTimer;
use crate::pipeline::Output;
use crate::targets;
use bytemuck::bytes_of;
use wgpu::*;

pub(super) mod media;
pub(super) mod pipelines;
mod soften;

/// 每个像素上最近的冰背面有多远（红）、最近的水面有多远（绿），沿视线方向量。
pub(super) const MARKS: TextureFormat = TextureFormat::Rg16Float;
/// 没有冰背面、没有水的地方填这么远，半精度浮点数装得下。
const NOTHING: f64 = 60000.;

/// 画哪一段。
#[derive(Clone, Copy)]
pub(super) enum Side {
    BehindWater = 0,
    BeforeWater = 1,
}

/// 冰和玻璃的长期资源。
pub(super) struct Clear {
    behind: Behind,
    soften: soften::Soften,
    steps: soften::Steps,
    marks: TextureView,
    table: Buffer,
    sampler: Sampler,
    /// 绑定组依赖的原点缓冲，换新时重建。
    origins: Buffer,
    /// 记距离时、上色时各用一组；记距离时不能读正在写的那张。
    groups: [BindGroup; 2],
}

impl VoxelRenderer {
    /// 看得见的区块里有哪些半透明方块。
    pub(super) fn sheets(&self) -> Sheets {
        self.selection.sheets(&self.chunks).or(self.spaces.sheets())
    }

    /// 备好贴图和绑定组。`color`、`depth` 是场景的颜色和深度。
    pub(crate) fn prepare_clear(&mut self, device: &Device, [color, depth]: [&Texture; 2]) {
        if self.clear_failed || !self.sheets().clear {
            return;
        }
        let origins = self.origins.buffer().clone();
        let kept = self.clear.take();
        let clear = match kept {
            Some(c) if c.behind.fits(color) && c.origins == origins => c,
            _ => match crate::guarded(device, || self.new_clear(device, color, depth, origins)) {
                Ok(c) => {
                    self.spaces.all.values_mut().for_each(|s| s.clear = None);
                    c
                }
                Err(e) => {
                    eprintln!("透明介质通道不可用，已跳过：{e}");
                    self.clear_failed = true;
                    return;
                }
            },
        };
        let table = media::Table {
            liquids: self.water.liquids.0,
            items: self.surfaces.media(),
        };
        self.queue.write_buffer(&clear.table, 0, bytes_of(&table));
        let missing = self.spaces.all.iter().filter(|(_, s)| s.clear.is_none());
        let made = crate::guarded(device, || {
            missing
                .map(|(id, s)| {
                    let maps = (&clear.behind, &clear.marks, &clear.table, &clear.sampler);
                    (*id, self.clear_groups(device, maps, s.buffers()))
                })
                .collect::<Vec<_>>()
        });
        let Ok(made) = made else {
            eprintln!("透明介质绑定失败，已跳过");
            self.clear_failed = true;
            return;
        };
        for (id, groups) in made {
            if let Some(space) = self.spaces.all.get_mut(&id) {
                space.clear = Some(groups);
            }
        }
        self.clear = Some(clear);
    }

    fn new_clear(
        &self,
        device: &Device,
        color: &Texture,
        depth: &Texture,
        origins: Buffer,
    ) -> Clear {
        let behind = Behind::new(device, color, depth, soften::LEVELS);
        let soften = soften::Soften::new(device, color.format());
        let steps = soften.steps(device, &behind.color);
        let output = Output {
            format: MARKS,
            samples: 1,
        };
        let size = [color.width(), color.height()];
        let usage = TextureUsages::TEXTURE_BINDING;
        let marks = targets::texture(device, "clear marks", size, output, usage)
            .create_view(&Default::default());
        let table = device.create_buffer(&BufferDescriptor {
            label: Some("clear media"),
            size: std::mem::size_of::<media::Table>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&SamplerDescriptor {
            label: Some("behind glass"),
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            mipmap_filter: MipmapFilterMode::Linear,
            ..Default::default()
        });
        let maps = (&behind, &marks, &table, &sampler);
        let groups = self.clear_groups(device, maps, [&origins, &self.spaces.rest]);
        Clear {
            behind,
            soften,
            steps,
            marks,
            table,
            sampler,
            origins,
            groups,
        }
    }

    fn clear_groups(
        &self,
        device: &Device,
        (behind, marks, table, sampler): (&Behind, &TextureView, &Buffer, &Sampler),
        [origins, place]: [&Buffer; 2],
    ) -> [BindGroup; 2] {
        let [color, depth] =
            [&behind.color, &behind.depth].map(|t| t.create_view(&Default::default()));
        // 记距离的那一步不读距离，先拿颜色占着位置。
        [&color, marks].map(|marks| {
            let entries = [
                (0, origins.as_entire_binding()),
                (1, BindingResource::TextureView(&color)),
                (2, BindingResource::TextureView(&depth)),
                (4, BindingResource::Sampler(sampler)),
                (super::spaces::PLACE_BINDING, place.as_entire_binding()),
                (
                    pipelines::MARKS_BINDING,
                    BindingResource::TextureView(marks),
                ),
                (pipelines::MEDIA_BINDING, table.as_entire_binding()),
            ]
            .map(|(binding, resource)| BindGroupEntry { binding, resource });
            device.create_bind_group(&BindGroupDescriptor {
                label: Some("clear"),
                layout: &self.layouts.clear,
                entries: &entries,
            })
        })
    }

    /// 这一帧画冰和玻璃要的东西；画面里没有时为 `None`。
    fn thick(&self) -> Option<(&Clear, &pipelines::ClearPipelines)> {
        let ready = self.clear.as_ref().zip(self.active().clear.as_ref());
        ready.filter(|_| self.sheets().clear)
    }

    fn draw_thick(
        &self,
        pass: &mut RenderPass<'_>,
        pipeline: &RenderPipeline,
        clear: &Clear,
        which: usize,
    ) {
        self.bind_solid(pass, pipeline);
        pass.set_bind_group(2, &clear.groups[which], &[]);
        batch::record_plan(
            pass,
            &self.translucent_arena,
            &self.selection.translucent,
            self.indirect.as_ref().map(|args| args.translucent.buffer()),
        );
        self.record_thick_spaces(pass, which);
    }

    /// 画水后面或水前面的冰和玻璃。
    pub(super) fn draw_clear(
        &self,
        encoder: &mut CommandEncoder,
        [color, depth]: [&Texture; 2],
        side: Side,
        timer: Option<&GpuTimer>,
    ) {
        let Some((clear, p)) = self.thick() else {
            return;
        };
        clear.behind.copy(encoder, color, depth);
        clear.soften.run(encoder, &clear.steps);
        let from = [color, depth];
        let [color, depth] = from.map(|t| t.create_view(&Default::default()));
        if matches!(side, Side::BehindWater) {
            let far = Color {
                r: NOTHING,
                g: NOTHING,
                ..Color::BLACK
            };
            let mut pass = begin(encoder, &clear.marks, LoadOp::Clear(far), &depth, false);
            self.draw_thick(&mut pass, &p.marks, clear, 0);
        }
        // 一块冰后面还有一块时，后面的先画。不能按颜色留光时，最近的那块要读到后面那块，再复制一次。
        for (k, pipeline) in p.drawn[side as usize].iter().enumerate() {
            if k > 0 && !p.dual {
                clear.behind.copy(encoder, from[0], from[1]);
                clear.soften.run(encoder, &clear.steps);
            }
            let mut pass = begin(encoder, &color, LoadOp::Load, &depth, false);
            if let Some(t) = timer {
                t.open(&mut pass);
            }
            self.draw_thick(&mut pass, pipeline, clear, 1);
            if let Some(t) = timer {
                t.close(&mut pass);
            }
        }
        if let Some(t) = timer {
            t.mark(encoder, "glass");
        }
    }

    /// 冰的表面写进深度和受光的那一层，雾、景深和运动信息才按冰算，不按冰后面的东西算。
    /// 镜头在水里时水下的通道靠深度认水面，不能改。
    pub(super) fn settle_clear(&self, encoder: &mut CommandEncoder, depth: &Texture) {
        let light = self.geometry.as_ref().map(|g| &g.layers[pipelines::LIGHT]);
        let Some(((clear, p), light)) = self.thick().zip(light).filter(|_| !self.is_sunk()) else {
            return;
        };
        let depth = depth.create_view(&Default::default());
        let mut pass = begin(encoder, light, LoadOp::Load, &depth, true);
        self.draw_thick(&mut pass, &p.settle, clear, 1);
    }
}

fn begin<'e>(
    encoder: &'e mut CommandEncoder,
    view: &TextureView,
    load: LoadOp<Color>,
    depth: &TextureView,
    write: bool,
) -> RenderPass<'e> {
    encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("clear"),
        color_attachments: &[Some(RenderPassColorAttachment {
            depth_slice: None,
            view,
            resolve_target: None,
            ops: Operations {
                load,
                store: StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: write.then_some(Operations {
                load: LoadOp::Load,
                store: StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        ..Default::default()
    })
}
