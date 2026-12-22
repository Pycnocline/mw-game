//! 最高档的雾、光柱和云影。先在云底铺一张云影图；场景画完后半分辨率沿视线走一遍，
//! 再按深度放大盖上去。着色器在 `shaders/top/shade.wgsl` 和 `shaders/top/air.wgsl`。
use super::effects::Effects;
use super::VoxelRenderer;
use crate::grid::VoxelGrid;
use crate::pipeline::Output;
use crate::targets;
use wgpu::*;

/// 雾有多亮。
const HALF: TextureFormat = TextureFormat::Rgba16Float;

/// 放大那一步的绑定布局：第 2 组是半分辨率的雾，第 3 组里有云图，其余沿用打光通道的。
#[derive(Clone)]
pub(super) struct Layout {
    half: BindGroupLayout,
    cover: PipelineLayout,
}

pub(crate) struct Pipelines {
    march: RenderPipeline,
    cover: RenderPipeline,
}

/// 一张按绘制尺寸减半的贴图。
pub(super) struct Half {
    view: TextureView,
    group: BindGroup,
}

impl Layout {
    pub fn new(
        device: &Device,
        globals: &BindGroupLayout,
        geometry: &BindGroupLayout,
        shadow: &BindGroupLayout,
    ) -> Self {
        let half = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("half air"),
            entries: &[BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::FRAGMENT,
                ty: BindingType::Texture {
                    sample_type: TextureSampleType::Float { filterable: false },
                    view_dimension: TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let cover = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("cover air"),
            bind_group_layouts: &[Some(globals), Some(geometry), Some(&half), Some(shadow)],
            immediate_size: 0,
        });
        Self { half, cover }
    }

    pub fn half(&self, device: &Device, size: [u32; 2]) -> Half {
        let output = Output {
            format: HALF,
            samples: 1,
        };
        let usage = TextureUsages::TEXTURE_BINDING;
        let size = size.map(|v| v.div_ceil(2));
        let view = targets::texture(device, "half air", size, output, usage)
            .create_view(&Default::default());
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("half air"),
            layout: &self.half,
            entries: &[BindGroupEntry {
                binding: 0,
                resource: BindingResource::TextureView(&view),
            }],
        });
        Half { view, group }
    }

    /// `lighting` 是打光通道的布局，走视线那一步要的东西和它一样。
    pub fn pipelines(
        &self,
        device: &Device,
        module: &ShaderModule,
        lighting: &PipelineLayout,
        output: Output,
    ) -> Pipelines {
        let make = |layout, entry, format, blend| {
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some("air"),
                layout: Some(layout),
                vertex: VertexState {
                    module,
                    entry_point: Some("light_vs"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(FragmentState {
                    module,
                    entry_point: Some(entry),
                    targets: &[Some(ColorTargetState {
                        format,
                        blend,
                        write_mask: ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                cache: None,
                multiview_mask: None,
            })
        };
        // 背后的颜色按剩下的比例留下，再加上雾的光；透明度不动。
        let over = BlendState {
            color: BlendComponent {
                src_factor: BlendFactor::One,
                dst_factor: BlendFactor::SrcAlpha,
                operation: BlendOperation::Add,
            },
            alpha: BlendComponent {
                src_factor: BlendFactor::Zero,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::Add,
            },
        };
        Pipelines {
            march: make(lighting, "march_air_fs", HALF, None),
            cover: make(&self.cover, "cover_air_fs", output.format, Some(over)),
        }
    }
}

pub(super) fn begin<'e>(
    encoder: &'e mut CommandEncoder,
    view: &TextureView,
    load: LoadOp<Color>,
) -> RenderPass<'e> {
    encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("air"),
        color_attachments: &[Some(RenderPassColorAttachment {
            depth_slice: None,
            view,
            resolve_target: None,
            ops: Operations {
                load,
                store: StoreOp::Store,
            },
        })],
        ..Default::default()
    })
}

impl VoxelRenderer {
    /// 画这一帧的云影图，在 `prepare` 之后、打光之前调用。
    pub(crate) fn draw_shade(&self, encoder: &mut CommandEncoder) {
        let Some(shadow) = self
            .shadow
            .as_ref()
            .filter(|_| self.effects.has(Effects::CLOUDS))
        else {
            return;
        };
        let (Some(view), Some(pipeline)) = (shadow.clouds.shade(), &self.pipelines.shade) else {
            return;
        };
        let mut pass = begin(encoder, view, LoadOp::Clear(Color::WHITE));
        pass.set_pipeline(pipeline);
        for (i, group) in self.groups.iter().enumerate() {
            pass.set_bind_group(i as u32, group, &[]);
        }
        pass.set_bind_group(3, &shadow.cloud_group, &[]);
        pass.draw(0..3, 0..1);
    }

    /// 给画好的场景加上雾和光柱。读场景深度，所以要在写深度的通道都结束之后。
    /// `grid` 里存着每格的天光，屋里的雾靠它暗下来；没有时按视线尽头那个面的天光估计。
    pub(crate) fn draw_mist(
        &self,
        device: &Device,
        grid: Option<&VoxelGrid>,
        encoder: &mut CommandEncoder,
        color: &TextureView,
    ) {
        if !self.effects.has(Effects::SHAFTS) {
            return;
        }
        let (Some(geometry), Some(air), Some(shadow)) =
            (&self.geometry, &self.active().air, &self.shadow)
        else {
            return;
        };
        let fresh = self.read_geometry(device, None, grid);
        let mut pass = begin(encoder, &geometry.air.view, LoadOp::Clear(Color::BLACK));
        pass.set_pipeline(&air.march);
        pass.set_bind_group(0, &self.groups[0], &[]);
        pass.set_bind_group(1, fresh.as_ref().unwrap_or(&geometry.group), &[]);
        pass.set_bind_group(3, &shadow.group, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        let mut pass = begin(encoder, color, LoadOp::Load);
        pass.set_pipeline(&air.cover);
        pass.set_bind_group(0, &self.groups[0], &[]);
        pass.set_bind_group(1, fresh.as_ref().unwrap_or(&geometry.group), &[]);
        pass.set_bind_group(2, &geometry.air.group, &[]);
        pass.set_bind_group(3, &shadow.group, &[]);
        pass.draw(0..3, 0..1);
    }
}
