//! 手的两条管线，和每帧要换的顶点、贴图数组。画图层与叠图见 `layer`。
use super::{HandVertex, Uniform, IMAGE};
use crate::voxel::compose::Image;
use wgpu::*;

/// 手的着色器：火苗的形状和世界里的同一份。
pub(crate) const SOURCE: &str = concat!(
    include_str!("../voxel/shaders/flame_shape.wgsl"),
    include_str!("shader.wgsl")
);

pub(super) const LAYER: TextureFormat = TextureFormat::Rgba8Unorm;
pub(super) const SAMPLES: u32 = 4;

pub(super) struct Draw<'a> {
    pub size: [u32; 2],
    pub uniform: &'a [u8],
    pub globals: &'a Buffer,
    pub day: &'a Buffer,
    pub exposure: Option<&'a Texture>,
    pub count: u32,
    pub targets: [Option<&'a TextureView>; 2],
}

pub(super) struct Layer {
    pub size: [u32; 2],
    pub samples: TextureView,
    pub depth: TextureView,
    pub resolved: TextureView,
    pub shown: BindGroup,
}

pub(super) struct Kit {
    pub(super) model: RenderPipeline,
    pub(super) composite: RenderPipeline,
    pub(super) uniform: Buffer,
    pub(super) vertices: Buffer,
    pub(super) images: Option<(u64, TextureView)>,
    pub(super) sampler: Sampler,
    pub(super) one: TextureView,
    pub(super) layer: Option<Layer>,
}

pub(super) fn texture(
    device: &Device,
    label: &str,
    size: [u32; 2],
    format: TextureFormat,
    samples: u32,
    usage: TextureUsages,
) -> TextureView {
    device
        .create_texture(&TextureDescriptor {
            label: Some(label),
            size: Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: samples,
            dimension: TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

impl Kit {
    pub fn new(device: &Device, window: TextureFormat) -> Self {
        let model = {
            let module = device.create_shader_module(ShaderModuleDescriptor {
                label: Some("hand"),
                source: ShaderSource::Wgsl(SOURCE.into()),
            });
            let attributes =
                vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Uint32];
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some("hand"),
                layout: None,
                vertex: VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    buffers: &[VertexBufferLayout {
                        array_stride: std::mem::size_of::<HandVertex>() as u64,
                        step_mode: VertexStepMode::Vertex,
                        attributes: &attributes,
                    }],
                    compilation_options: Default::default(),
                },
                primitive: PrimitiveState {
                    cull_mode: Some(Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(DepthStencilState {
                    format: TextureFormat::Depth32Float,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(CompareFunction::Less),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: MultisampleState {
                    count: SAMPLES,
                    ..Default::default()
                },
                fragment: Some(FragmentState {
                    module: &module,
                    entry_point: Some("fs"),
                    targets: &[Some(LAYER.into())],
                    compilation_options: Default::default(),
                }),
                cache: None,
                multiview_mask: None,
            })
        };
        let composite = {
            let module = device.create_shader_module(include_wgsl!("composite.wgsl"));
            let constants = [("to_linear", f64::from(u8::from(window.is_srgb())))];
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some("hand composite"),
                layout: None,
                vertex: VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(FragmentState {
                    module: &module,
                    entry_point: Some("fs"),
                    targets: &[Some(ColorTargetState {
                        format: window,
                        blend: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: ColorWrites::ALL,
                    })],
                    compilation_options: PipelineCompilationOptions {
                        constants: &constants,
                        ..Default::default()
                    },
                }),
                cache: None,
                multiview_mask: None,
            })
        };
        let buffer = |label, size, usage| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size,
                usage: usage | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let size = std::mem::size_of::<Uniform>() as u64;
        let one = texture(
            device,
            "hand exposure one",
            [1, 1],
            TextureFormat::R8Unorm,
            1,
            TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT,
        );
        Self {
            uniform: buffer("hand uniform", size, BufferUsages::UNIFORM),
            vertices: buffer("hand vertices", 64 * 1024, BufferUsages::VERTEX),
            sampler: device.create_sampler(&Default::default()),
            model,
            composite,
            images: None,
            one,
            layer: None,
        }
    }

    pub fn upload(
        &mut self,
        device: &Device,
        queue: &Queue,
        key: u64,
        images: &[Image],
        vertices: &[HandVertex],
    ) {
        let bytes: &[u8] = bytemuck::cast_slice(vertices);
        if self.vertices.size() < bytes.len() as u64 {
            self.vertices = device.create_buffer(&BufferDescriptor {
                label: Some("hand vertices"),
                size: (bytes.len() as u64).next_power_of_two(),
                usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        queue.write_buffer(&self.vertices, 0, bytes);
        if self.images.as_ref().is_some_and(|(k, _)| *k == key) {
            return;
        }
        let size = Extent3d {
            width: IMAGE,
            height: IMAGE,
            depth_or_array_layers: images.len() as u32,
        };
        let array = device.create_texture(&TextureDescriptor {
            label: Some("hand images"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for (layer, image) in images.iter().enumerate() {
            let px = image.resized(IMAGE).px;
            queue.write_texture(
                TexelCopyTextureInfo {
                    origin: Origin3d {
                        z: layer as u32,
                        ..Origin3d::ZERO
                    },
                    ..array.as_image_copy()
                },
                &px,
                TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(IMAGE * 4),
                    rows_per_image: Some(IMAGE),
                },
                Extent3d {
                    depth_or_array_layers: 1,
                    ..size
                },
            );
        }
        let view = array.create_view(&TextureViewDescriptor {
            dimension: Some(TextureViewDimension::D2Array),
            ..Default::default()
        });
        self.images = Some((key, view));
    }
}
