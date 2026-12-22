//! Sun shadow map resources for the tiers that cast shadows.
use super::clouds::{self, Clouds};
use crate::pipeline::DEPTH;
use wgpu::*;

/// Largest half-width in blocks any tier covers; see [`Tier::shadow_map`](super::pack::Tier::shadow_map).
pub const RADIUS: f32 = 64.;

pub struct Shadow {
    pub view: TextureView,
    sampler: Sampler,
    /// 立体云的贴图，和阴影图绑在同一组。
    pub(super) clouds: Clouds,
    pub group: BindGroup,
    /// 画云图时用的同一组，不含云图自己。
    pub(super) cloud_group: BindGroup,
    /// Map edge in texels.
    pub size: u32,
    /// Half-width in blocks the map covers.
    pub radius: f32,
}

pub(super) fn layout(device: &Device) -> BindGroupLayout {
    let own = [
        BindGroupLayoutEntry {
            binding: 0,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Texture {
                sample_type: TextureSampleType::Depth,
                view_dimension: TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        },
        BindGroupLayoutEntry {
            binding: 1,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Sampler(SamplerBindingType::Comparison),
            count: None,
        },
    ];
    let entries: Vec<_> = own.into_iter().chain(clouds::layout_entries()).collect();
    device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some("voxel shadow"),
        entries: &entries,
    })
}

/// Depth texture and the group that samples it.
pub(super) fn create(
    device: &Device,
    layout: &BindGroupLayout,
    (size, radius): (u32, f32),
    clouds: Clouds,
) -> Shadow {
    let texture = device.create_texture(&TextureDescriptor {
        label: Some("voxel shadow map"),
        size: Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: DEPTH,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = texture.create_view(&TextureViewDescriptor::default());
    let sampler = device.create_sampler(&SamplerDescriptor {
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        compare: Some(CompareFunction::LessEqual),
        address_mode_u: AddressMode::ClampToEdge,
        address_mode_v: AddressMode::ClampToEdge,
        ..Default::default()
    });
    let [group, cloud_group] = groups(device, layout, &view, &sampler, &clouds);
    Shadow {
        view,
        sampler,
        clouds,
        group,
        cloud_group,
        size,
        radius,
    }
}

fn groups(
    device: &Device,
    layout: &BindGroupLayout,
    view: &TextureView,
    sampler: &Sampler,
    clouds: &Clouds,
) -> [BindGroup; 2] {
    [false, true].map(|drawing| {
        let own = [
            BindGroupEntry {
                binding: 0,
                resource: BindingResource::TextureView(view),
            },
            BindGroupEntry {
                binding: 1,
                resource: BindingResource::Sampler(sampler),
            },
        ];
        let entries: Vec<_> = own.into_iter().chain(clouds.entries(drawing)).collect();
        device.create_bind_group(&BindGroupDescriptor {
            label: Some("voxel shadow"),
            layout,
            entries: &entries,
        })
    })
}

impl Shadow {
    /// 云图换了尺寸后重建绑定。
    pub(super) fn rebind(&mut self, device: &Device, layout: &BindGroupLayout) {
        [self.group, self.cloud_group] =
            groups(device, layout, &self.view, &self.sampler, &self.clouds);
    }
}

/// Depth-only pipeline that fills the shadow map.
pub(super) fn pipeline(
    device: &Device,
    module: &ShaderModule,
    layout: &PipelineLayout,
) -> RenderPipeline {
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("voxel shadow"),
        layout: Some(layout),
        vertex: VertexState {
            module,
            entry_point: Some("shadow_vs"),
            buffers: &[super::pipeline_set::VERTICES],
            compilation_options: Default::default(),
        },
        primitive: PrimitiveState {
            cull_mode: Some(Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(true),
            depth_compare: Some(CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: DepthBiasState {
                constant: 2,
                slope_scale: 2.,
                clamp: 0.,
            },
        }),
        multisample: MultisampleState::default(),
        fragment: None,
        cache: None,
        multiview_mask: None,
    })
}

impl super::VoxelRenderer {
    /// 高档光柱通道要的资源。只有内置高档包走这条通道，自带包照旧在自己的着色器里做。
    pub(crate) fn shaft_source(&self) -> Option<crate::shafts::Source<'_>> {
        let builtin = self.pack.linear();
        let wanted = self.effects.has(super::effects::Effects::SHAFTS);
        let shadow = self
            .shadow
            .as_ref()
            .filter(|_| builtin && wanted && self.shadow_on)?;
        Some(crate::shafts::Source {
            globals: &self.globals,
            shadow: &shadow.view,
        })
    }

    /// Picks chunks near the viewer that may cast shadows into view, sorts them
    /// by arena page for batched rendering, and uploads the indirect args. Origins
    /// are shared with the main pass and already written by `prepare`.
    pub(super) fn select_shadow_casters(
        &mut self,
        device: &Device,
        queue: &Queue,
        eye: glam::Vec3,
    ) {
        if !self.shadow_on {
            self.shadow_plan.clear();
            return;
        }
        if !self.shadow_dirty {
            return;
        }
        let radius = self.shadow.as_ref().map_or(RADIUS, |s| s.radius);
        let reach = (radius + 14.) * (radius + 14.);
        let table = &self.chunks;
        let near = (0..table.len() as u32).filter(|&slot| {
            table.chunk(slot).opaque.is_some()
                && super::select::distance_sq(table, slot, eye) <= reach
        });
        self.shadow_order.sort(table, eye, near);
        self.shadow_order.truncate(super::MAX_SHADOW);
        super::select::plan_opaque(
            table,
            &self.shadow_order,
            &mut self.shadow_heads,
            &mut self.shadow_plan,
        );
        if let Some(args) = &mut self.indirect {
            args.shadow
                .write_bytes(device, queue, bytemuck::cast_slice(&self.shadow_plan.cmds));
        }
    }

    /// Renders the sun shadow map when dirty, batched by arena page.
    /// Call before the main pass; skips cleanly when clean, baseline tier, or sun too low.
    pub fn draw_shadow(&self, encoder: &mut CommandEncoder) {
        if !(self.shadow_on && self.shadow_dirty) {
            return;
        }
        let (Some(shadow), Some(pipeline)) = (&self.shadow, &self.pipelines.shadow) else {
            return;
        };
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("voxel shadow"),
            color_attachments: &[],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &shadow.view,
                depth_ops: Some(Operations {
                    load: LoadOp::Clear(1.),
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.groups[0], &[]);
        pass.set_bind_group(1, &self.groups[1], &[]);
        pass.set_bind_group(2, &self.groups[2], &[]);
        super::batch::record_plan(
            &mut pass,
            &self.arena,
            &self.shadow_plan,
            self.indirect.as_ref().map(|args| args.shadow.buffer()),
        );
    }
}
