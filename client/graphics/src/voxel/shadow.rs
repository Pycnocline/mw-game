//! Sun shadow map resources for the high tier.
use super::pack::ShaderPack;
use crate::pipeline::DEPTH;
use wgpu::*;

/// Shadow map edge in texels, and the half-width in blocks it covers.
pub const SIZE: u32 = 2048;
pub const RADIUS: f32 = 64.;

pub struct Shadow {
    pub view: TextureView,
    pub group: BindGroup,
    pub pipeline: RenderPipeline,
}

pub(super) fn layout(device: &Device) -> BindGroupLayout {
    device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some("voxel shadow"),
        entries: &[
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
        ],
    })
}

/// Depth texture, its sampling group and the depth-only pipeline that fills it.
pub(super) fn create(
    device: &Device,
    module: &ShaderModule,
    layout: &BindGroupLayout,
    pass_layout: &PipelineLayout,
    buffers: &[VertexBufferLayout],
    pack: &ShaderPack,
) -> Option<Shadow> {
    (pack.tier == super::pack::Tier::High).then(|| {
        let texture = device.create_texture(&TextureDescriptor {
            label: Some("voxel shadow map"),
            size: Extent3d {
                width: SIZE,
                height: SIZE,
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
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(&view),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::Sampler(&sampler),
                },
            ],
        });
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("voxel shadow"),
            layout: Some(pass_layout),
            vertex: VertexState {
                module,
                entry_point: Some("shadow_vs"),
                buffers,
                compilation_options: Default::default(),
            },
            primitive: PrimitiveState {
                cull_mode: Some(Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(DepthStencilState {
                format: DEPTH,
                depth_write_enabled: true,
                depth_compare: CompareFunction::LessEqual,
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
            multiview: None,
        });
        Shadow {
            view,
            group,
            pipeline,
        }
    })
}

impl super::VoxelRenderer {
    /// Picks chunks near the viewer that may cast shadows into view and
    /// uploads their origins into the dedicated growable `shadow_origins` buffer.
    pub(super) fn select_shadow_casters(
        &mut self,
        device: &Device,
        queue: &Queue,
        eye: glam::Vec3,
    ) {
        self.shadow_draw.clear();
        if !self.shadow_on {
            return;
        }
        let reach = (RADIUS + 14.) * (RADIUS + 14.);
        let mut near: Vec<([i32; 3], f32)> = self
            .chunks
            .iter()
            .filter(|(_, c)| c.opaque.is_some())
            .map(|(k, _)| {
                let c = glam::Vec3::new(k[0] as f32, k[1] as f32, k[2] as f32) * 16.
                    + glam::Vec3::splat(8.);
                (*k, c.distance_squared(eye))
            })
            .filter(|(_, d)| *d <= reach)
            .collect();
        near.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        near.truncate(super::MAX_SHADOW);
        let data: Vec<[f32; 4]> = near
            .iter()
            .map(|(key, _)| {
                let o = key.map(|v| (v * 16) as f32);
                [o[0], o[1], o[2], 0.]
            })
            .collect();
        self.shadow_draw = near.into_iter().map(|n| n.0).collect();
        if self
            .shadow_origins
            .write_bytes(device, queue, bytemuck::cast_slice(&data))
        {
            self.shadow_origin_group = super::gpu_buf::origin_bind_group(
                device,
                &self.origin_layout,
                self.shadow_origins.buffer(),
            );
        }
    }

    /// Renders the sun shadow map. Call before the main pass; does nothing in
    /// the baseline tier or when the sun is too low.
    pub fn draw_shadow(&self, encoder: &mut CommandEncoder) {
        let Some(shadow) = self.shadow.as_ref().filter(|_| self.shadow_on) else {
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
        pass.set_pipeline(&shadow.pipeline);
        pass.set_bind_group(0, &self.groups[0], &[]);
        pass.set_bind_group(1, &self.groups[1], &[]);
        pass.set_bind_group(2, &self.shadow_origin_group, &[]);
        let mut bound = None;
        for (i, key) in self.shadow_draw.iter().enumerate() {
            let Some(part) = &self.chunks[key].opaque else {
                continue;
            };
            let slot = i as u32;
            if bound != Some(part.page) {
                self.arena.bind(&mut pass, part.page);
                bound = Some(part.page);
            }
            let first = part.first_index;
            pass.draw_indexed(
                first..first + part.index_count,
                part.base_vertex as i32,
                slot..slot + 1,
            );
        }
    }
}
